import functools
import json
import math
import os
import random
import sys
import time

import bpy
import numpy as np
import OpenImageIO as oiio
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import human

LOOK = json.load(open(os.path.join(HERE, "treatments.json")))
POSE = None
MASKS = {"skin": ("base", 0), "hair": ("base", 1), "cloth": ("base", 2), "hat": ("extra", 0), "glass": ("extra", 1), "gold": ("extra", 2), "brow": ("mark", 0), "lash": ("mark", 1), "eye": ("mark", 2)}
HAIR = {"black": (0.012, 0.010, 0.009), "dark": (0.035, 0.020, 0.013), "brown": (0.085, 0.042, 0.021), "light": (0.22, 0.125, 0.06),
        "blond": (0.45, 0.30, 0.15), "red": (0.24, 0.065, 0.022), "grey": (0.23, 0.225, 0.22), "white": (0.52, 0.515, 0.505)}


def output(t, name, value):
    a = t.nodes.new("ShaderNodeOutputAOV")
    a.aov_name = name
    if isinstance(value, tuple):
        a.inputs["Color"].default_value = (*value, 1)
    else:
        t.links.new(value, a.inputs["Color"])


def mark(m, kind):
    name, i = MASKS[kind]
    output(m.node_tree, name, tuple(1.0 if k == i else 0.0 for k in range(3)))
    return m


def cover(m, alpha):
    t = m.node_tree
    t.links.new(alpha, t.nodes["Principled BSDF"].inputs["Alpha"])
    for a in [n for n in t.nodes if n.type == "OUTPUT_AOV"]:
        t.links.new(scaled(t, tuple(a.inputs["Color"].default_value)[:3], alpha), a.inputs["Color"])


def picture(t, path, data=False):
    i = t.nodes.new("ShaderNodeTexImage")
    i.image = bpy.data.images.load(path, check_existing=True)
    if data:
        i.image.colorspace_settings.name = "Non-Color"
    return i


def ramp(t, value, a, b, c, d):
    r = t.nodes.new("ShaderNodeMapRange")
    for k, x in zip(("From Min", "From Max", "To Min", "To Max"), (a, b, c, d)):
        r.inputs[k].default_value = x
    t.links.new(value, r.inputs["Value"])
    return r.outputs[0]


def scaled(t, color, by):
    c = t.nodes.new("ShaderNodeVectorMath")
    c.operation = "SCALE"
    if isinstance(color, (tuple, list)):
        c.inputs[0].default_value = color
    else:
        t.links.new(color, c.inputs[0])
    if isinstance(by, float):
        c.inputs["Scale"].default_value = by
    else:
        t.links.new(by, c.inputs["Scale"])
    return c.outputs[0]


def grey(t, color):
    g = t.nodes.new("ShaderNodeRGBToBW")
    t.links.new(color, g.inputs[0])
    return g.outputs[0]


def bump(t, b, height, strength, distance):
    n = t.nodes.new("ShaderNodeBump")
    n.inputs["Strength"].default_value = strength
    n.inputs["Distance"].default_value = distance
    t.links.new(height, n.inputs["Height"])
    t.links.new(n.outputs[0], b.inputs["Normal"])


def base_material(name, kind, rough=0.6, specular=0.35):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Roughness"].default_value = rough
    b.inputs["Specular IOR Level"].default_value = specular
    mark(m, kind)
    return m, m.node_tree, b


def node_material(name, kind, look, tint=None, rough=0.6, alpha=False, relief=0.0, range_=(0.0, 0.55, 0.35, 1.9)):
    m, t, b = base_material(name, kind, rough)
    if not look["texture"]:
        b.inputs["Base Color"].default_value = (*(tint or look["color"]), 1)
        return m
    i = picture(t, look["texture"])
    out = i.outputs["Color"]
    if relief:
        bump(t, b, grey(t, out), relief, 0.02)
    if tint is not None:
        out = scaled(t, tint, ramp(t, grey(t, out), *range_))
    t.links.new(out, b.inputs["Base Color"])
    if alpha:
        cover(m, ramp(t, i.outputs["Alpha"], *((0.80, 0.98) if kind == "glass" else (0.25, 0.75)), 0.0, 1.0))
    return m


def skin_material(path, second, mix, grade):
    m, t, b = base_material("skin", "skin", 0.48, 0.45)
    out = picture(t, path).outputs["Color"]
    if second:
        x = t.nodes.new("ShaderNodeMix")
        x.data_type = "RGBA"
        x.inputs[0].default_value = mix
        t.links.new(out, x.inputs[6])
        t.links.new(picture(t, second).outputs["Color"], x.inputs[7])
        out = x.outputs[2]
    t.links.new(out, b.inputs["Base Color"])
    recolor(m, *grade)
    noise = t.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 42.0
    noise.inputs["Detail"].default_value = 6.0
    where = t.nodes.new("ShaderNodeNewGeometry")
    t.links.new(where.outputs["Position"], noise.inputs["Vector"])
    t.links.new(ramp(t, noise.outputs[0], 0.3, 0.7, 0.42, 0.58), b.inputs["Roughness"])
    add = t.nodes.new("ShaderNodeMath")
    add.operation = "MULTIPLY_ADD"
    add.inputs[1].default_value = 0.25
    t.links.new(noise.outputs[0], add.inputs[0])
    t.links.new(grey(t, out), add.inputs[2])
    bump(t, b, add.outputs[0], 0.35, 0.03)
    b.subsurface_method = "RANDOM_WALK_SKIN"
    b.inputs["Subsurface Weight"].default_value = 1.0
    b.inputs["Subsurface Radius"].default_value = (1.0, 0.35, 0.2)
    b.inputs["Subsurface Scale"].default_value = 0.035
    lips = t.nodes.new("ShaderNodeAttribute")
    lips.attribute_name = "lips"
    output(t, "lips", lips.outputs["Color"])
    return m


def recolor(m, hue=0.5, sat=1.0, val=1.0):
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    h = t.nodes.new("ShaderNodeHueSaturation")
    h.inputs["Hue"].default_value, h.inputs["Saturation"].default_value, h.inputs["Value"].default_value = hue, sat, val
    links = b.inputs["Base Color"].links
    if links:
        t.links.new(links[0].from_socket, h.inputs["Color"])
    else:
        h.inputs["Color"].default_value = b.inputs["Base Color"].default_value
    t.links.new(h.outputs[0], b.inputs["Base Color"])


def plain(name, color, rough=0.8, metal=0.0, weave=0.0):
    m, t, b = base_material(name, "gold" if metal else "hat", rough)
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Metallic"].default_value = metal
    if weave:
        n = t.nodes.new("ShaderNodeTexNoise")
        n.inputs["Scale"].default_value = weave
        n.inputs["Detail"].default_value = 4.0
        bump(t, b, n.outputs[0], 0.25, 0.02)
    return m


def lathe(center, radii, profile, material, tilt=0.0, n=72, lift=None):
    v, f = [], []
    c, s = math.cos(tilt), math.sin(tilt)
    for k, (r, h) in enumerate(profile):
        for i in range(n):
            a = math.tau * i / n
            x, z = math.sin(a) * radii[0] * r, math.cos(a) * radii[1] * r
            y = h + (lift(a, k) if lift else 0.0)
            v.append((center[0] + x, center[1] + y * c - z * s, center[2] + z * c + y * s))
    for k in range(len(profile) - 1):
        for i in range(n):
            j = (i + 1) % n
            f.append([k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i])
    return build("lathe", np.array(v), f, np.zeros((1, 2)), [[0] * 4 for _ in f], material, smooth=1)[0]


def skull(v):
    h = v[:13380]
    m = (h[:, 1] > h[:, 1].max() - 0.62) & (h[:, 1] < h[:, 1].max() - 0.42)
    p = h[m]
    lo, hi = p.min(0), p.max(0)
    return (0.0, h[:, 1].max(), (lo[2] + hi[2]) / 2), ((hi[0] - lo[0]) / 2, (hi[2] - lo[2]) / 2)


def brim(v, low):
    h = v[:13380]
    top = h[:, 1].max()
    p = h[(h[:, 1] > top - low - 0.12) & (h[:, 1] < top - low + 0.16)]
    lo, hi = p.min(0), p.max(0)
    return np.array([0.0, top - low, (lo[2] + hi[2]) / 2]), np.array([(hi[0] - lo[0]) / 2, (hi[2] - lo[2]) / 2])


def peaked_cap(v, color, band):
    at, r = brim(v, 0.74)
    cloth, dark, gold = plain("cap", color, 0.9, weave=60.0), plain("band", band, 0.8, weave=80.0), plain("gold", (0.75, 0.55, 0.22), 0.35, 1.0)
    size = (r[0] * 1.10, r[1] * 1.07)
    lathe(at, size, [(0.98, 0.0), (1.0, 0.02), (1.0, 0.30), (0.99, 0.32)], dark, -0.10)
    up = lambda a, k: 0.11 * math.cos(a) * (k > 0)
    lathe(at, size, [(1.0, 0.30), (1.12, 0.40), (1.20, 0.50), (1.21, 0.55), (1.15, 0.61), (0.7, 0.66), (0.0, 0.67)], cloth, -0.10, lift=up)
    lathe(at, (r[0] * 1.11, r[1] * 1.08), [(1.0, 0.27), (1.015, 0.29), (1.0, 0.31)], gold, -0.10)
    n, pv, pf = 32, [], []
    for i in range(n + 1):
        a = -1.15 + 2.3 * i / n
        for k in range(7):
            q = k / 6
            out = 1.00 + q * 0.40 * math.cos(a * 1.34)
            pv.append((math.sin(a) * r[0] * out, at[1] + 0.09 - q * 0.20 + 0.06 * (1 - math.cos(a)), at[2] + math.cos(a) * r[1] * out + 0.02))
    for i in range(n):
        for k in range(6):
            pf.append([i * 7 + k, i * 7 + k + 1, i * 7 + k + 8, i * 7 + k + 7])
    build("peak", np.array(pv), pf, np.zeros((1, 2)), [[0] * 4 for _ in pf], plain("peak", (0.01, 0.01, 0.012), 0.28), smooth=1)
    c, k = math.cos(0.10), math.sin(0.10)
    front = r[1] * 1.13
    lathe((0, at[1] + 0.40 * c + front * k + 0.04, at[2] + front * c - 0.02), (0.085, 0.03), [(0.0, -0.11), (0.6, -0.10), (1.0, 0.0), (0.6, 0.10), (0.0, 0.11)], gold, 0.0, 24)


def dome(v, color, height, low=0.62, wide=1.09, rough=0.9):
    at, r = brim(v, low)
    lathe(at, (r[0] * wide, r[1] * (wide - 0.02)), [(0.99, 0.0), (1.01, 0.03), (1.0, height * 0.6), (0.93, height * 0.85), (0.70, height), (0.0, height + 0.05)], plain("dome", color, rough, weave=50.0), -0.14)


def turban(v, color):
    at, r = brim(v, 0.86)
    m = plain("turban", color, 0.95, weave=40.0)
    for i in range(6):
        h = 0.02 + i * 0.125
        w = 1.06 + 0.19 * math.sin(math.pi * (i + 0.9) / 6.6) - 0.05 * max(0, i - 3)
        k = i
        lathe((0, at[1] + h, at[2] - 0.02 * i), (r[0] * w, r[1] * w), [(0.86, -0.04), (1.02, -0.02), (1.08, 0.04), (1.08, 0.10), (1.02, 0.17), (0.84, 0.19)], m, -0.16 + 0.07 * (i % 2), lift=lambda a, _k: 0.05 * math.sin(a + k * 2.4))
    lathe((0, at[1] + 0.62, at[2] - 0.1), (r[0], r[1]), [(1.0, 0.0), (0.9, 0.14), (0.6, 0.22), (0.0, 0.25)], m, -0.14)


def scarf(v, faces, color, man=False):
    h = v[:13380]
    top = h[:, 1].max()
    c, r = skull(v)
    z = c[2] + 0.02
    wide = np.abs(h[(h[:, 1] > top - 2.3) & (h[:, 1] < top - 0.5), 0]).max()
    x0, z0 = max(r[0] * 1.17, wide * (1.06 if man else 1.0)), r[1] * 1.08
    rows = [(0.0, 0.10, 1, 1), (0.30, 0.075, 1, 1), (0.55, 0.0, 1, 1), (0.76, -0.14, 1, 1), (0.91, -0.35, 1, 1), (0.99, -0.62, 1, 1), (1.02, -0.92, 1, 1), (1.02, -1.25, 1, 1), (1.0, -1.55, 1, 1), (0.98, -1.85, 1, 1)]
    if man:
        rows += [(1.04, -2.2, 1, 0.98), (1.14, -2.6, 1.05, 0.98), (1.32, -3.0, 1.15, 1.0), (1.55, -3.4, 1.3, 1.05), (1.75, -3.9, 1.4, 1.1)]
    else:
        rows += [(0.94, -2.15, 1, 1.0), (0.95, -2.42, 1.02, 1.03), (1.10, -2.70, 1.14, 1.08), (1.36, -3.00, 1.32, 1.1), (1.60, -3.35, 1.5, 1.14), (1.80, -3.9, 1.6, 1.2)]
    fine = []
    for a, b in zip(rows, rows[1:]):
        for i in range(6):
            fine.append(tuple(p + (q - p) * i / 6 for p, q in zip(a, b)))
    fine.append(rows[-1])
    cy = top - (1.12 if man else 1.28)
    ax, high, low = (0.92, 0.50, 1.0) if man else (0.88, 0.66, 0.96)

    def gap(ang, y):
        if abs(ang) > math.pi / 2:
            return 9.0
        if man and y < cy:
            return abs(ang) / ax
        return math.sqrt((ang / ax) ** 2 + ((y - cy) / (high if y > cy else low)) ** 2)

    tree = BVHTree.FromPolygons(v.tolist(), [list(f) for f in faces])

    def hug(ang, y):
        d = Vector((math.sin(ang), 0, math.cos(ang)))
        hit = tree.ray_cast(Vector((0, y, z)) + d * 3.0, -d)
        return 3.0 - hit[3] if hit[0] is not None else 0.0

    chin = h[(np.abs(h[:, 0]) < 0.1) & (h[:, 2] > 0.9)][:, 1].min() + 0.12

    def across(ang, k, level):
        w, y, sx, sz = level
        fold = 0.020 * math.sin(ang * 9 + y * 2.2) * min(1, max(0, -y - 0.7)) + 0.010 * math.sin(ang * 23 - y * 5) * min(1, max(0, -y - 0.4))
        if not man:
            fall = min(1, max(0, (-y - 1.75) / 0.5))
            fold += 0.045 * fall * math.sin(7.0 * (y + 0.55 * ang)) + 0.030 * fall * math.sin(13.0 * (y - 0.42 * ang) + 1.0)
        q = w * (1 + fold)
        rad = 1 / math.hypot(math.sin(ang) / max(x0 * q * sx, 1e-6), math.cos(ang) / max(z0 * q * sz, 1e-6)) if w else 0.0
        yy = top + y
        if w and -2.45 < y < -0.05:
            g = gap(ang, yy)
            near = (max(hug(ang, yy), hug(ang, chin) - 0.25 * (chin - yy)) if yy < chin else hug(ang, yy)) + 0.055
            close = 1 - min(1, max(0, (g - 1.0) / (0.5 if man else 0.9)))
            if man and yy < cy:
                close = 0.0
            rad = max(rad + (near - rad) * close, near)
        return math.sin(ang) * rad, yy, z + math.cos(ang) * rad

    n = 200
    vs, gaps = [], []
    for k, level in enumerate(fine):
        for i in range(n):
            ang = math.tau * i / n
            ang = ang - math.tau if ang > math.pi else ang
            vs.append(across(ang, k, level))
            gaps.append(min(gap(ang, top + level[1]), 3.0))
    fs = [[k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i] for k in range(len(fine) - 1) for i in range(n)]
    m = plain("scarf", color, 0.93, weave=70.0)
    t = m.node_tree
    a = t.nodes.new("ShaderNodeAttribute")
    a.attribute_name = "gap"
    edge = t.nodes.new("ShaderNodeMath")
    edge.operation = "GREATER_THAN"
    edge.inputs[1].default_value = 1.0
    t.links.new(a.outputs["Fac"], edge.inputs[0])
    cover(m, edge.outputs[0])
    o, _ = build("scarf", np.array(vs), fs, np.zeros((1, 2)), [[0] * 4 for _ in fs], m, smooth=0)
    at = o.data.attributes.new("gap", "FLOAT", "POINT")
    at.data.foreach_set("value", np.array(gaps, np.float32))
    e = o.modifiers.new("even", "SMOOTH")
    e.factor, e.iterations = 0.5, 5
    o.modifiers.new("fine", "SUBSURF").render_levels = 1
    grid = np.array(vs).reshape(len(fine), n, 3)
    level = np.array([f[1] for f in fine])[::-1]

    def surface(ang, y):
        i = (ang % math.tau) / math.tau * n
        a0, f = int(i) % n, i - int(i)
        col = grid[:, a0] * (1 - f) + grid[:, (a0 + 1) % n] * f
        return np.array([np.interp(y - top, level, col[::-1, j]) for j in range(3)])

    if man:
        path = [(-ax, top - 3.8 + (cy - top + 3.8) * i / 40) for i in range(40)] + [(-ax * math.cos(math.pi * i / 60), cy + high * math.sin(math.pi * i / 60)) for i in range(61)] + [(ax, cy + (top - 3.8 - cy) * i / 40) for i in range(1, 41)]
    else:
        path = [(ax * math.cos(math.tau * i / 120), cy + (high if math.sin(math.tau * i / 120) > 0 else low) * math.sin(math.tau * i / 120)) for i in range(120)]
    line = np.array([surface(a, y) for a, y in path])
    for _ in range(4):
        line[1:-1] = (line[:-2] + 2 * line[1:-1] + line[2:]) / 4
    tube(line, 0.030, plain("hem", tuple(k * 0.92 for k in color), 0.93), not man)
    if man:
        for d in (0.0, 0.085):
            lathe((0, c[1] - 0.38 + d, z), (x0, z0), [(0.96, 0.0), (1.04, 0.0), (1.065, 0.035), (1.04, 0.07), (0.96, 0.07), (0.96, 0.0)], plain("agal", (0.01, 0.01, 0.01), 0.7, weave=90.0), -0.12)


def tube(line, radius, material, closed):
    n, m = len(line), 10
    ahead = np.roll(line, -1, 0) - np.roll(line, 1, 0)
    if not closed:
        ahead[0], ahead[-1] = line[1] - line[0], line[-1] - line[-2]
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True)
    side = np.cross(ahead, np.array([0.0, 0.15, 1.0]))
    side /= np.linalg.norm(side, axis=1, keepdims=True)
    up = np.cross(side, ahead)
    a = np.linspace(0, math.tau, m, endpoint=False)
    vs = (line[:, None] + radius * (np.cos(a)[None, :, None] * side[:, None] + np.sin(a)[None, :, None] * up[:, None])).reshape(-1, 3)
    fs = [[i * m + k, i * m + (k + 1) % m, ((i + 1) % n) * m + (k + 1) % m, ((i + 1) % n) * m + k] for i in range(n if closed else n - 1) for k in range(m)]
    build("tube", vs, fs, np.zeros((1, 2)), [[0] * 4 for _ in fs], material, smooth=1)


def collar(v):
    n = v[:13380]
    neck = lambda low: n[(n[:, 1] > n[:, 1].max() - low - 0.08) & (n[:, 1] < n[:, 1].max() - low + 0.08) & (np.abs(n[:, 0]) < 0.9)]
    ring = min((neck(low) for low in (2.1, 2.2, 2.3, 2.4, 2.5)), key=lambda r: np.ptp(r[:, 0]))
    lo, hi = ring.min(0), ring.max(0)
    lathe((0, n[:, 1].max() - 2.62, (lo[2] + hi[2]) / 2), ((hi[0] - lo[0]) / 2 * 1.05, (hi[2] - lo[2]) / 2 * 1.08), [(1.0, -0.05), (1.02, 0.0), (0.99, 0.24), (0.97, 0.25)], plain("collar", (0.8, 0.8, 0.77), 0.6), 0.22)


def place(v):
    p = POSE(v)
    return np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1)


def build(name, verts, faces, vt, uvs, material, keep=None, smooth=2):
    if keep is not None:
        pairs = [(f, u) for f, u in zip(faces, uvs) if all(keep[i] for i in f)]
        faces, uvs = [p[0] for p in pairs], [p[1] for p in pairs]
    used = np.unique([i for f in faces for i in f])
    remap = np.full(len(verts), -1)
    remap[used] = np.arange(len(used))
    v = verts[used]
    me = bpy.data.meshes.new(name)
    me.from_pydata(place(v).tolist(), [], [[int(remap[i]) for i in f] for f in faces])
    layer = me.uv_layers.new(name="uv")
    layer.data.foreach_set("uv", np.array([vt[i] for u in uvs for i in u]).ravel())
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.materials.append(material)
    me.update()
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    if smooth:
        s = o.modifiers.new("smooth", "SUBSURF")
        s.levels = s.render_levels = smooth
    return o, used


fit_of = functools.lru_cache(80)(human.Fit)


def fitted(group, name, v, kind, tint=None, rough=0.7, alpha=None, smooth=1, relief=0.0, range_=(0.0, 0.55, 0.35, 1.9), turned=None):
    d = os.path.join(human.PACKS, group, name)
    files = [x for x in sorted(os.listdir(d)) if x.endswith(".mhclo")]
    f = fit_of(os.path.join(d, files[0]))
    ov, vt, faces, uvs, _ = f.mesh()
    look = f.look()
    m = node_material(name, kind, look, tint, rough, look["alpha"] if alpha is None else alpha, relief, range_)
    p = f.place(v)[: len(ov)]
    o, _ = build(name, turned(p) if turned else p, faces, vt, uvs, m, smooth=smooth)
    return o, f


def hair_material(color, ash=0.0):
    m = bpy.data.materials.new("strands")
    m.use_nodes = True
    t = m.node_tree
    t.nodes.remove(t.nodes["Principled BSDF"])
    b = t.nodes.new("ShaderNodeBsdfHairPrincipled")
    b.parametrization = "COLOR"
    b.inputs["Roughness"].default_value = 0.48
    b.inputs["Radial Roughness"].default_value = 0.42
    b.inputs["Random Roughness"].default_value = 0.2
    b.inputs["IOR"].default_value = 1.36
    info = t.nodes.new("ShaderNodeHairInfo")
    x = t.nodes.new("ShaderNodeMix")
    x.data_type = "RGBA"
    x.inputs[6].default_value = (*color, 1)
    x.inputs[7].default_value = (0.62, 0.61, 0.60, 1)
    t.links.new(ramp(t, info.outputs["Random"], 1 - ash - 0.02, 1 - ash + 0.02, 0.0, 1.0) if ash else ramp(t, info.outputs["Random"], 0, 1, 0.0, 0.03), x.inputs[0])
    t.links.new(x.outputs[2], b.inputs["Color"])
    t.links.new(b.outputs[0], t.nodes["Material Output"].inputs["Surface"])
    mark(m, "hair")
    return m


def strands(v, faces, weights, flow, count, material, radius, seed, spread, curl=0.0):
    r = np.random.default_rng(seed)
    quads = np.array([f if len(f) == 4 else [*f, f[-1]] for f in faces if weights[f].max() > 0.02])
    p = v[quads]
    normal = np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 1])
    area = np.linalg.norm(normal, axis=1) + 1e-9
    normal /= area[:, None]
    vn = np.zeros_like(v)
    for k in range(4):
        np.add.at(vn, quads[:, k], normal)
    vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-6)
    chance = area * weights[quads].mean(1)
    tree = BVHTree.FromPolygons(v.tolist(), [list(f) for f in faces])

    def roots(n):
        q = r.choice(len(quads), n, p=chance / chance.sum())
        a, b = r.random((2, n))
        w = np.stack([(1 - a) * (1 - b), a * (1 - b), a * b, (1 - a) * b], 1)
        at = (p[q] * w[..., None]).sum(1)
        nn = (vn[quads[q]] * w[..., None]).sum(1)
        g = (weights[quads[q]] * w).sum(1)
        ok = g > r.random(n) * 0.9
        return at[ok], nn[ok] / np.maximum(np.linalg.norm(nn[ok], axis=1, keepdims=True), 1e-6), g[ok]

    steps = 7
    at, nn, g = roots(2600)
    lines = np.zeros((len(at), steps, 3))
    lines[:, 0] = at - nn * 0.01
    here, norm = at.copy(), nn.copy()
    for k in range(1, steps):
        d, length, lift = flow(here, norm)
        d = d - norm * (d * norm).sum(1, keepdims=True)
        d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-6)
        go = here + d * (length * (1 - lift) / (steps - 1))[:, None]
        for i in range(len(go)):
            co, no, _, _ = tree.find_nearest(go[i])
            if co is not None:
                here[i], n2 = co, np.array(no)
                norm[i] = n2 if n2 @ norm[i] > 0 else -n2
        t = k / (steps - 1)
        lines[:, k] = here + norm * (length * lift * math.sin(t * math.pi * 0.62))[:, None]
    kd = KDTree(len(at))
    for i, a in enumerate(at):
        kd.insert(a, i)
    kd.balance()
    at2, nn2, g2 = roots(count)
    near = np.array([[x[1] for x in kd.find_n(a, 3)] for a in at2])
    far = np.linalg.norm(at[near] - at2[:, None], axis=2) + 1e-3
    share = (1 / far) / (1 / far).sum(1, keepdims=True)
    away = lines[near] - lines[near][:, :, :1]
    shape = (away * share[..., None, None]).sum(1)
    size = r.uniform(0.72, 1.08, len(at2)) * (0.35 + 0.65 * np.clip(g2 * 1.6, 0, 1))
    t = np.linspace(0, 1, steps)
    wild = r.normal(0, spread, (len(at2), 3))
    pts = (at2 - nn2 * 0.01)[:, None] + shape * size[:, None, None] + wild[:, None] * (t ** 1.5)[None, :, None]
    if curl:
        phase = r.uniform(0, math.tau, (len(at2), 1, 3))
        pts = pts + curl * (t[None, :, None] ** 0.6) * np.sin(phase + t[None, :, None] * r.uniform(5, 9, (len(at2), 1, 3)))
    pts = place(pts.reshape(-1, 3))
    c = bpy.data.hair_curves.new("strands")
    c.add_curves([steps] * len(at2))
    c.position_data.foreach_set("vector", pts.astype(np.float32).ravel())
    thick = np.tile(radius * (1 - 0.75 * t ** 2), len(at2)).astype(np.float32)
    c.attributes.new("radius", "FLOAT", "POINT") if "radius" not in c.attributes else None
    c.attributes["radius"].data.foreach_set("value", thick)
    c.materials.append(material)
    o = bpy.data.objects.new("strands", c)
    bpy.context.collection.objects.link(o)


def soft(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def scalp(style):
    b = human.base()[0]
    x, y, z = np.abs(b[:, 0]), b[:, 1], b[:, 2]
    line = 7.88 + 0.10 * soft(x, 0.15, 0.45) - 0.55 * soft(x, 0.45, 0.66)
    if style == "receding":
        line += 0.24 * soft(x, 0.08, 0.36) * soft(0.62 - x, 0.0, 0.2)
    top = soft(y, line - 0.03, line + 0.09)
    side = soft(-z, -0.42, -0.30) * soft(y, 6.78 + 0.28 * soft(z, -0.2, 0.3), 7.05 + 0.28 * soft(z, -0.2, 0.3))
    w = np.where(z > 0.35, top * soft(y, 7.3, 7.5), np.maximum(side, top * (y > 7.5)))
    ear = (x > 0.70) & (y < 7.62) & (y > 6.95) & (z > -0.05) & (z < 0.55)
    w = np.where(ear, 0, w)
    if style == "ring":
        w = w * soft(-y, -7.95, -7.68)
    if style == "crown":
        w = w * (1 - 0.92 * np.exp(-((b[:, 0] / 0.42) ** 2 + ((z + 0.05) / 0.55) ** 2) ** 2) * (y > 7.9))
    w[13380:] = 0
    return w


def combed(v, style, part, tight):
    top = v[:13380, 1].max()
    mid = v[:13380][v[:13380, 1] > top - 1.0][:, 2].mean()
    long = {"buzz": 0.055, "short": 0.36, "receding": 0.34, "crown": 0.22, "ring": 0.16}[style]
    near = {"buzz": 0.05, "short": 0.15, "receding": 0.15, "crown": 0.14, "ring": 0.15}[style]
    if tight:
        long, near = min(long, 0.15), min(near, 0.09)

    def flow(p, n):
        up = soft(p[:, 1], top - 1.0, top - 0.5)
        one = np.ones(len(p))
        if style == "short":
            over = np.stack([np.where(p[:, 0] * part > -0.30, part * 0.95, -part * 0.6), 0 * one, -0.55 * one], 1)
        else:
            over = np.stack([p[:, 0] * 0.25, 0 * one, -one], 1)
        down = np.stack([0 * one, -one, np.where(p[:, 2] > mid, -0.55, -0.15)], 1)
        d = over * up[:, None] + down * (1 - up)[:, None]
        length = long * up + near * (1 - up)
        lift = 0.75 * one if style == "buzz" or tight else 0.24 * up + 0.12 * (1 - up)
        return d, length, lift

    return flow


def grown(v, style):
    chin = v[:13380][(np.abs(v[:13380, 0]) < 0.1) & (v[:13380, 2] > 0.9)][:, 1].min()
    n = {"stubble": 0.035, "moustache": 0.15, "goatee": 0.20, "short": 0.14, "full": 0.42}[style]

    def flow(p, norm):
        x = p[:, 0]
        lip = np.exp(-((p[:, 1] - chin - 0.72) / 0.10) ** 2) * (np.abs(x) < 0.42)
        d = np.stack([np.sign(x) * 0.9 * lip - x * 0.35 * (1 - lip), -np.ones(len(p)), 0.10 * np.ones(len(p))], 1)
        low = soft(chin + 0.55 - p[:, 1], 0.0, 0.7)
        length = n * (0.55 + 0.45 * low) * (1 - lip) + min(n, 0.15) * lip
        return d, length, np.full(len(p), 0.55 if style == "stubble" else 0.30)

    return flow


def whiskers(style):
    b = human.base()[0]
    x, y, z = np.abs(b[:, 0]), b[:, 1], b[:, 2]
    f = soft(z, 0.05, 0.25)
    jaw = f * soft(-(y - 0.55 * soft(x, 0.34, 0.74)), -6.74, -6.60) * soft(y, 6.02, 6.16)
    lips = np.exp(-np.minimum((x / 0.27) ** 4 + ((y - 6.60) / 0.118) ** 4, 60))
    lip = np.exp(-np.minimum((x / 0.36) ** 6 + ((y - 6.765) / 0.055) ** 4, 60)) * soft(z, 0.8, 1.0)
    if style == "moustache":
        w = lip
    elif style == "goatee":
        w = np.maximum(lip, jaw * soft(-x, -0.30, -0.20) * soft(z, 0.95, 1.15))
    else:
        w = np.maximum(jaw * (1 - lips) * (1 - 0.35 * soft(x, 0.42, 0.62)), lip)
    w = np.where((x > 0.70) & (y > 6.90) & (z > -0.05) & (z < 0.55), 0, w)
    w[13380:] = 0
    return w


def lips():
    out = np.zeros((len(human.base()[0]), 3))
    for k, name in enumerate(("upper", "lower")):
        i, o = human.target(f"mouth/mouth-{name}lip-volume-incr")
        w = np.linalg.norm(o, axis=1)
        out[i, k] = w / w.max()
    return out


def clear(mode):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    pr = bpy.context.preferences.addons["cycles"].preferences
    for kind in () if os.environ.get("NI_CPU") else ("OPTIX", "CUDA"):
        try:
            pr.compute_device_type = kind
            pr.get_devices()
            for d in pr.devices:
                d.use = d.type == kind
            s.cycles.device = "GPU"
            break
        except TypeError:
            pass
    s.cycles.samples = int(os.environ.get("NI_SAMPLES", mode["samples"]))
    s.cycles.use_adaptive_sampling = False
    s.cycles.use_denoising = mode["denoise"]
    if mode["denoise"]:
        s.cycles.denoiser = "OPTIX" if s.cycles.device == "GPU" else "OPENIMAGEDENOISE"
    s.cycles.max_bounces = 8
    s.cycles.transparent_max_bounces = 32
    s.render.film_transparent = True
    s.render.use_persistent_data = False
    i = s.render.image_settings
    i.media_type = "MULTI_LAYER_IMAGE"
    i.file_format = "OPEN_EXR_MULTILAYER"
    i.color_depth = "16"
    l = s.view_layers[0]
    l.use_pass_diffuse_color = l.use_pass_diffuse_direct = l.use_pass_diffuse_indirect = l.use_pass_normal = l.use_pass_z = True
    for name in ("base", "extra", "mark", "lips"):
        l.aovs.add().name = name
    s.cycles_curves.shape = "RIBBONS"
    return s


def gather(path, about):
    wanted = {"Combined": "beauty", "Diffuse Color": "color", "Diffuse Direct": "direct", "Diffuse Indirect": "bounce", "Normal": "normal", "Depth": "depth", "base": "base", "extra": "extra", "mark": "mark", "lips": "lips"}
    f = oiio.ImageInput.open(path)
    out, part = {}, 0
    while f.seek_subimage(part, 0):
        a = f.read_image(part, 0, 0, f.spec().nchannels, "half")
        names = f.spec().channelnames
        for name, key in wanted.items():
            chans = [k for k, n in enumerate(names) if f".{name}." in "." + n]
            if chans:
                order = sorted(chans, key=lambda k: "RGBAXYZ".index(names[k][-1]) if names[k][-1] in "RGBAXYZ" else 0)
                out[key] = a[..., order].squeeze()
        part += 1
    f.close()
    np.savez(path[:-4] + ".npz", about=json.dumps(about), **out)
    os.remove(path)


def light(where, size, power, color, aim):
    d = bpy.data.lights.new("l", "AREA")
    d.shape, d.size, d.energy, d.color = "DISK", size, power, color
    o = bpy.data.objects.new("l", d)
    o.location = where
    o.rotation_euler = (Vector(aim) - Vector(where)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(o)


def directed(spec):
    r = random.Random("sitting " + spec["id"][:-2])
    p = LOOK["pose"]
    moods = LOOK["moods"]
    spec = {**spec, "mood": r.choices(list(moods), list(moods.values()))[0]}
    spec["turn"] = math.radians(spec["yaw"]) * r.uniform(*p["return"])
    spec["nod"], spec["roll"] = math.radians(r.uniform(*p["nod"])), math.radians(r.uniform(*p["roll"]))
    woman = spec["male"] < 0.5
    spec["brows"] = r.choice(LOOK["brows"]["women" if woman else "men"])
    spec["part"] = r.choice((-1, 1))
    return spec


def gaze(v, camera):
    most = math.radians(LOOK["pose"]["gaze"])

    def turned(p):
        out = p.copy()
        for side in (p[:, 0] > 0, p[:, 0] <= 0):
            q = p[side]
            c = np.array([(q[:, 0].min() + q[:, 0].max()) / 2, (q[:, 1].min() + q[:, 1].max()) / 2, q[:, 2].max() - (q[:, 1].max() - q[:, 1].min()) / 2])
            now, ahead = POSE(np.stack([c, c + [0, 0, 0.1]]))
            d, f = camera - now, ahead - now
            aim = lambda a: (math.atan2(a[0], a[2]), math.atan2(a[1], math.hypot(a[0], a[2])))
            (ya, pa), (yb, pb) = aim(d), aim(f)
            yaw, lift = max(-most, min(most, ya - yb)), max(-most, min(most, pa - pb))
            w = q - c
            z, y = w[:, 2] * math.cos(lift) - w[:, 1] * math.sin(lift), w[:, 1] * math.cos(lift) + w[:, 2] * math.sin(lift)
            out[side] = np.stack([w[:, 0] * math.cos(yaw) + z * math.sin(yaw), y, z * math.cos(yaw) - w[:, 0] * math.sin(yaw)], 1) + c
        return out

    return turned


def skin_file(name):
    d = os.path.join(human.PACKS, "skins", name)
    every = [x for x in sorted(os.listdir(d)) if x.lower().endswith((".png", ".jpg"))]
    return os.path.join(d, ([x for x in every if "diffuse" in x.lower()] or every)[0])


def portrait(spec, path, name, size):
    global POSE
    mode = LOOK["modes"][name]
    s = clear(mode)
    spec = directed(spec)
    v = human.person(spec, LOOK["face"])
    POSE = human.Pose(v, spec["turn"], spec["nod"], spec["roll"])
    _, vt, faces, uvs, groups = human.base()
    keep = np.zeros(len(v), bool)
    keep[:13380] = True
    for c in spec["clothes"]:
        o, f = fitted("clothes", c, v, "cloth", spec.get("cloth"), 0.85, relief=0.2)
        if spec.get("dye"):
            hue, sat, val = spec["dye"]
            recolor(o.data.materials[0], hue, min(sat, 0.28), val)
        for i in f.delete:
            keep[i] = False
    body = [(f, u) for f, u, g in zip(faces, uvs, groups) if g == "body"]
    bf, bu = [b[0] for b in body], [b[1] for b in body]
    m = skin_material(skin_file(spec["skin"]), skin_file(spec["skin2"]) if spec.get("skin2") else None, spec["skin_mix"], LOOK["skins"].get(spec["skin"].rsplit("_", 1)[0], (0.5, 0.88, 1.0)))
    o, used = build("body", v, bf, vt, bu, m, keep)
    a = o.data.attributes.new("lips", "FLOAT_VECTOR", "POINT")
    a.data.foreach_set("vector", lips()[used].astype(np.float32).ravel())
    color = HAIR[spec["hair_color"]]
    tight = spec["race"].get("african", 0) > 0.9
    ash = 0.18 if spec["age"] > 50 and spec["hair_color"] in ("dark", "brown", "black") else 0.0
    if spec["hair"] in ("short", "receding", "ring", "crown", "buzz"):
        style, cut = spec["hair"], "short" if spec["hair"] == "buzz" else spec["hair"]
        w = scalp(cut)
        if spec.get("extra") in ("cap", "turban", "kufi"):
            low = POSE.top - {"kufi": 0.62, "cap": 0.74, "turban": 0.86}[spec["extra"]]
            w = w * soft(-(v[:, 1] - 0.10 * v[:, 2]), -low, -low + 0.12)
        strands(v, bf, w, combed(v, style, spec["part"], tight), 110000 if tight else 80000, hair_material(color, ash), 0.0024, spec["seed"], 0.010 if style == "buzz" else 0.016, 0.020 if tight else 0.0)
    elif spec["hair"]:
        fitted("hair", spec["hair"], v, "hair", tuple(color), 0.45, True, 1, 0.3)
    if spec["beard"]:
        w = whiskers(spec["beard"])
        strands(v, bf, w, grown(v, spec["beard"]), 18000 if spec["beard"] == "stubble" else 60000, hair_material(tuple(c * 0.8 for c in color), ash), 0.0021, spec["seed"] + 1, 0.02, 0.014 if tight else 0.0)
    fitted("eyebrows", spec["brows"], v, "brow", tuple(c * (0.95 if spec["male"] < 0.5 else 0.7) for c in color), 0.8, True, 0)
    fitted("eyelashes", spec["lashes"], v, "lash", (0.01, 0.008, 0.007), 0.8, True, 0)
    c = dict(LOOK["camera"])
    c["drop"] -= c["hats"].get(spec.get("extra"), 0.0)
    aim = Vector((0.0, -POSE.pivot[2] - 0.1, POSE.top - c["drop"]))
    yaw = math.radians(spec["yaw"])
    at = aim + Vector((math.sin(yaw) * c["distance"], -math.cos(yaw) * c["distance"], c["rise"]))
    e, _ = fitted("eyes", "high-poly", v, "eye", None, 0.06, True, 1, turned=gaze(v, np.array([at.x, at.z, -at.y])))
    for n in e.data.materials[0].node_tree.nodes:
        if n.type == "TEX_IMAGE":
            n.image = bpy.data.images.load(os.path.join(human.PACKS, "eyes/materials", spec["eyes"] + "_eye.png"))
    recolor(e.data.materials[0], *LOOK["iris"][spec["eyes"]])
    e.data.materials[0].node_tree.nodes["Principled BSDF"].inputs["IOR"].default_value = 2.0
    if spec["glasses"]:
        fitted("clothes", spec["glasses"], v, "glass", None, 0.3, True, 0)
    extra = spec.get("extra")
    if extra == "cap":
        peaked_cap(v, spec["cap"], spec["band"])
    elif extra == "clerical":
        collar(v)
    elif extra == "turban":
        turban(v, spec["cap"])
    elif extra == "kufi":
        dome(v, spec["cap"], 0.42)
    elif extra in ("scarf", "ghutra"):
        scarf(v, bf, spec["cap"], extra == "ghutra")
    cam = bpy.data.cameras.new("cam")
    cam.lens, cam.sensor_width, cam.sensor_fit, cam.sensor_height = c["lens"], 36, "VERTICAL", c["height"]
    co = bpy.data.objects.new("cam", cam)
    co.location = at
    co.rotation_euler = (aim - at).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(co)
    s.camera = co
    side = 1 if spec["yaw"] > 0 else -1
    turn = np.array([[math.cos(yaw), -math.sin(yaw)], [math.sin(yaw), math.cos(yaw)]])
    for l in ("key", "fill", "rim"):
        if l in mode:
            x, y, z = mode[l]["at"]
            x, y = turn @ np.array([x * side, y])
            light(aim + Vector((x, y, z)), mode[l]["size"], mode[l]["power"], mode[l]["color"], aim)
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = mode["world"]
    s.world = w
    s.render.resolution_x, s.render.resolution_y = [k * mode["scale"] for k in size]
    s.render.filepath = path[:-4] + ".exr"
    bpy.ops.render.render(write_still=True)
    gather(path[:-4] + ".exr", {k: spec[k] for k in ("id", "age", "male", "yaw", "hair", "hair_color", "beard", "glasses", "extra", "cap", "eyes")})


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    specs = json.load(open(a[0]))
    names = a[2].split(",")
    only = set(a[3].split(",")) if len(a) > 3 else None
    for name in names:
        os.makedirs(os.path.join(a[1], name), exist_ok=True)
    for s in specs:
        if only is not None and s["id"] not in only:
            continue
        for name in names:
            p = os.path.join(a[1], name, s["id"] + ".npz")
            if not os.path.exists(p):
                t0 = time.time()
                portrait(s, p, name, s.get("size", (320, 400)))
                print("done", name, s["id"], round(time.time() - t0, 1), flush=True)
