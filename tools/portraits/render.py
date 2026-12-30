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
import bones
import flesh
import growth
import human

soft = flesh.soft
LOOK = json.load(open(os.path.join(HERE, "treatments.json")))
POSE = None
MASKS = {"skin": ("base", 0), "hair": ("base", 1), "cloth": ("base", 2), "hat": ("extra", 0), "glass": ("extra", 1), "gold": ("extra", 2), "brow": ("mark", 0), "lash": ("mark", 1), "eye": ("mark", 2), "stubble": ("beard", 0)}
HAIR = {"black": (0.012, 0.010, 0.009), "dark": (0.035, 0.020, 0.013), "brown": (0.085, 0.042, 0.021), "light": (0.22, 0.125, 0.06),
        "blond": (0.45, 0.30, 0.15), "red": (0.165, 0.068, 0.031), "grey": (0.23, 0.225, 0.22), "white": (0.52, 0.515, 0.505)}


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
    for a in [n for n in t.nodes if n.type == "OUTPUT_AOV" and n.aov_name != "lips"]:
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


def node_material(name, kind, look, tint=None, rough=0.6, alpha=False, relief=0.0, range_=(0.0, 0.55, 0.35, 1.9), lens=0.0):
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
        if kind == "glass":
            output(t, "lips", (0.0, 0.0, 1.0))
        cover(m, ramp(t, i.outputs["Alpha"], *((0.80, 0.98) if kind == "glass" else (0.25, 0.75)), lens, 1.0))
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
    ears = human.base()[0][:13380, 1] < 7.47 if REAL else False
    p = h[(h[:, 1] > top - low - 0.12) & (h[:, 1] < top - low + 0.16) & ~np.asarray(ears)]
    lo, hi = p.min(0), p.max(0)
    return np.array([0.0, top - low, (lo[2] + hi[2]) / 2]), np.array([(hi[0] - lo[0]) / 2, (hi[2] - lo[2]) / 2])


def peaked_cap(v, color, band):
    at, r = brim(v, HAT_LOW["cap"])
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


HAT_LOW = {"kufi": 0.62, "cap": 0.76, "turban": 0.94}


def dome(v, color, height, low=0.62, wide=1.09, rough=0.9):
    at, r = brim(v, low)
    lathe(at, (r[0] * wide, r[1] * (wide - 0.02)), [(0.99, 0.0), (1.01, 0.03), (1.0, height * 0.6), (0.93, height * 0.85), (0.70, height), (0.0, height + 0.05)], plain("dome", color, rough, weave=50.0), -0.14)


def turban(v, color, real=False, low=HAT_LOW["turban"]):
    at, r = brim(v, low)
    m = plain("turban", color, 0.95, weave=40.0)
    if real:
        return wound(at, r, m)
    for i in range(6):
        h = 0.02 + i * 0.125
        w = 1.06 + 0.19 * math.sin(math.pi * (i + 0.9) / 6.6) - 0.05 * max(0, i - 3)
        k = i
        lathe((0, at[1] + h, at[2] - 0.02 * i), (r[0] * w, r[1] * w), [(0.86, -0.04), (1.02, -0.02), (1.08, 0.04), (1.08, 0.10), (1.02, 0.17), (0.84, 0.19)], m, -0.16 + 0.07 * (i % 2), lift=lambda a, _k: 0.05 * math.sin(a + k * 2.4))
    lathe((0, at[1] + 0.62, at[2] - 0.1), (r[0], r[1]), [(1.0, 0.0), (0.9, 0.14), (0.6, 0.22), (0.0, 0.25)], m, -0.14)


def lattice(p, faces_closed, material, name):
    rows, n = p.shape[:2]
    fs = [[k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i] for k in range(rows - 1) for i in range(n if faces_closed else n - 1)]
    return build(name, p.reshape(-1, 3), fs, np.zeros((1, 2)), [[0] * 4 for _ in fs], material, smooth=0)[0]


def outward(p):
    along = np.roll(p, -1, 1) - np.roll(p, 1, 1)
    n = growth.unit(np.cross(along, np.gradient(p, axis=0)) + 1e-9 * np.array([0, 1, 0]))
    middle = p.mean((0, 1))
    return n * np.where((n * (p - middle)).sum(-1, keepdims=True) < 0, -1.0, 1.0)


def pleats(phase, sharp=1.3):
    return (1 - np.abs(np.sin(phase))) ** sharp


def wound(at, r, m):
    n, rows = 420, 260
    a = np.linspace(0, math.tau, n, endpoint=False)[None, :]
    t = np.linspace(0, 1, rows)[:, None]
    wide = np.interp(t, (0.0, 0.05, 0.30, 0.55, 0.78, 0.92, 1.0), (1.03, 1.11, 1.25, 1.27, 1.12, 0.70, 0.0))
    high = np.interp(t, (0.0, 0.05, 0.30, 0.55, 0.78, 0.92, 1.0), (0.0, 0.03, 0.24, 0.50, 0.72, 0.82, 0.84))
    x, z = np.sin(a) * r[0] * wide, np.cos(a) * r[1] * wide
    y = high + 0.10 * np.cos(a) * t - 0.03 * np.cos(a)
    p = np.stack([at[0] + x, at[1] + y + 0 * a, at[2] - 0.10 * t + z], -1)
    flat = p.reshape(-1, 3)
    wander = flesh.noise(flat * np.array([1.6, 2.2, 1.6]), 3).reshape(rows, n)
    cross = 0.95 * np.abs(np.angle(np.exp(1j * (a - 0.25)))) + 0.30 * np.sin(2 * a + 0.8)
    lap = (t * 6.5 + cross * (0.35 + 0.65 * t) + 0.22 * wander) % 1.0
    band = lap ** 0.7 * soft(1 - lap, 0.0, 0.10)
    small = flesh.noise(np.stack([np.sin(a) * 2.2 + 0 * t, t * 34 + cross * 5, np.cos(a) * 2.2 + 0 * t], -1).reshape(-1, 3), 5).reshape(rows, n)
    fine = flesh.noise(np.stack([np.sin(a) * 5 + 0 * t, t * 80 + cross * 12, np.cos(a) * 5 + 0 * t], -1).reshape(-1, 3), 6).reshape(rows, n)
    fade = soft(t, 0.0, 0.06) * soft(1 - t, 0.02, 0.12)
    p = p + outward(p) * ((band - 0.5) * 0.085 + small * 0.020 + fine * 0.007)[..., None] * fade[..., None]
    lattice(p, True, m, "turban")


def scarf(v, faces, color, man=False, seed=None):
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
        for i in range(6 if seed is None else 16):
            fine.append(tuple(p + (q - p) * i / (6 if seed is None else 16) for p, q in zip(a, b)))
    fine.append(rows[-1])
    cy = top - (1.12 if man else 1.28)
    ax, high, low = (0.92, 0.50, 1.0) if man else (0.88, 0.66, 0.96 if seed is None else 0.87)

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
            near = (max(hug(ang, yy), hug(ang, chin) - 0.25 * (chin - yy)) if yy < chin else hug(ang, yy)) + (0.055 if seed is None or man else 0.034)
            close = 1 - min(1, max(0, (g - 1.0) / (0.5 if man else 0.9)))
            if man and yy < cy:
                close = 0.0 if seed is None else close * soft(yy, cy - 0.45, cy)
            rad = max(rad + (near - rad) * close, near)
        return math.sin(ang) * rad, yy, z + math.cos(ang) * rad

    n = 200 if seed is None else 360
    vs, gaps = [], []
    for k, level in enumerate(fine):
        for i in range(n):
            ang = math.tau * i / n
            ang = ang - math.tau if ang > math.pi else ang
            vs.append(across(ang, k, level))
            gaps.append(min(gap(ang, top + level[1]), 3.0))
    if seed is not None:
        vs = draped(np.array(vs).reshape(len(fine), n, 3), np.array(gaps).reshape(len(fine), n), top, man, seed % 9999).reshape(-1, 3)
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
    e.factor, e.iterations = 0.5, 5 if seed is None else 2
    o.modifiers.new("fine", "SUBSURF").render_levels = 1
    if seed is not None:
        w = o.modifiers.new("thick", "SOLIDIFY")
        w.thickness, w.offset = 0.012, -1.0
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
    tube(line, 0.030 if seed is None else 0.013, plain("hem", tuple(k * 0.92 for k in color), 0.93), not man)
    if man and seed is not None:
        for d in (0.0, 0.075):
            a = np.linspace(-math.pi, math.pi, 90, endpoint=False)
            ring = np.array([surface(k, c[1] - 0.40 + d + 0.07 * math.cos(k)) for k in a])
            for _ in range(12):
                ring = (np.roll(ring, 1, 0) + 2 * ring + np.roll(ring, -1, 0)) / 4
            ring = ring + growth.unit((ring - ring.mean(0)) * np.array([1, 0, 1])) * 0.022
            tube(ring, 0.036, plain("agal", (0.01, 0.01, 0.01), 0.7, weave=90.0), True)
    elif man:
        for d in (0.0, 0.085):
            lathe((0, c[1] - 0.38 + d, z), (x0, z0), [(0.96, 0.0), (1.04, 0.0), (1.065, 0.035), (1.04, 0.07), (0.96, 0.07), (0.96, 0.0)], plain("agal", (0.01, 0.01, 0.01), 0.7, weave=90.0), -0.12)


def draped(p, gap, top, man, seed):
    flat = p.reshape(-1, 3)
    shape = p.shape[:2]
    field = lambda k, s: flesh.noise(flat * np.array(k), seed + s).reshape(shape)
    slow, mid, quick = field((1.1, 0.8, 1.1), 1), field((2.7, 2.2, 2.7), 2), field((8.0, 6.0, 8.0), 3)
    down = top - p[..., 1]
    ang = np.arctan2(p[..., 0], p[..., 2] - p[..., 2].mean())
    free = soft(gap, 1.02, 1.45)
    if man:
        fall = soft(down, 0.75, 2.3)
        out = pleats(ang * 5.5 + 1.8 * slow + 0.5 * mid, 1.6) * 0.085 * fall + pleats(ang * 11 + 2.4 * mid, 1.4) * 0.035 * fall
        out += pleats(down * 5.0 + 1.6 * slow + 0.6 * np.abs(ang), 1.6) * 0.016 * (1 - fall) * soft(down, 0.2, 0.6)
    else:
        for _ in range(14):
            even = (np.roll(p, 1, 0) + 2 * p + np.roll(p, -1, 0)) / 4
            p = np.where(((down > 1.75) & (gap > 1.12))[..., None] & (np.arange(len(p)) < len(p) - 1)[:, None, None], even, p)
        low = soft(down, 0.45, 1.7) * soft(-down, -2.3, -1.7)
        out = pleats(gap * 3.6 + 1.5 * slow + 0.9 * np.sin(ang) + 0.30 * mid, 1.5) * (0.012 + 0.070 * low) * (0.6 + 0.4 * mid) * free
        neck = soft(down, 1.75, 2.25)
        edge = (down - 2.25) * 0.86 + 0.50 * ang + 0.05 * slow
        over = soft(-edge, -0.025, 0.025)
        lines = np.where(edge < 0, edge * 6.5 + 0.9 * slow, (down - 2.2) * 4.6 - 1.5 * ang + 1.2 * slow)
        out += neck * (0.045 * over + pleats(lines, 1.2) * 0.050 * (0.7 + 0.3 * mid) * soft(np.abs(edge), 0.0, 0.10))
        out += pleats(gap * 8.0 + 2.6 * slow, 1.4) * 0.010 * free * (1 - neck)
        level = growth.unit(p * np.array([1.0, 0.0, 1.0]) - np.array([0.0, 0.0, 1.0]) * p[..., 2].mean())
        out = out * soft(down, 0.0, 0.35)
        out += quick * 0.0045 * soft(gap, 1.0, 1.2)
        return p + (outward(p) * (1 - neck)[..., None] + level * neck[..., None]) * out[..., None]
    out += quick * 0.0055 * soft(gap, 1.0, 1.2) + mid * 0.012 * free
    return p + outward(p) * (out * soft(down, 0.0, 0.35))[..., None]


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


def pieces(count, faces):
    up = list(range(count))

    def top(a):
        while up[a] != a:
            up[a] = up[up[a]]
            a = up[a]
        return a

    for f in faces:
        for a in f[1:]:
            up[top(a)] = top(f[0])
    return np.array([top(i) for i in range(count)])


def fitted(group, name, v, kind, tint=None, rough=0.7, alpha=None, smooth=1, relief=0.0, range_=(0.0, 0.55, 0.35, 1.9), turned=None, thread=False, lens=0.0, without=(), only=(), drop=None):
    d = os.path.join(human.PACKS, group, name)
    files = [x for x in sorted(os.listdir(d)) if x.endswith(".mhclo")]
    f = fit_of(os.path.join(d, files[0]))
    ov, vt, faces, uvs, _ = f.mesh()
    look = f.look()
    m = node_material(name, kind, look, tint, rough, look["alpha"] if alpha is None else alpha, relief, range_, lens)
    if thread:
        woven(m)
    p = f.place(v)[: len(ov)]
    keep = None
    if without or only:
        part = pieces(len(ov), faces)
        keep = np.isin(part, part[list(only)]) if only else ~np.isin(part, part[list(without)])
    if drop:
        keep = ~drop(p)
    o, _ = build(name, turned(p) if turned else p, faces, vt, uvs, m, keep, smooth=smooth)
    return o, f


def under_jacket(p):
    middle = np.array([0.0, 0.0, np.median(p[:, 2])])
    away = growth.unit((p - middle) * np.array([1.0, 0.0, 1.0]))
    return p - away * (0.055 * soft(np.abs(p[:, 0]), 0.30, 0.55))[:, None] - np.array([0.0, 0.05, 0.0]) * soft(np.abs(p[:, 0]), 0.45, 0.8)[:, None]


def clear_of(tree, low, gap, deep=0.3):
    def out(p):
        p = p.copy()
        for i in np.nonzero(p[:, 1] > low)[0]:
            co, n, _, _ = tree.find_nearest(Vector(p[i]))
            if co is not None and -deep < (Vector(p[i]) - co) @ n < gap:
                p[i] = co + n * gap
        return p

    return out


def round_neck(v):
    faces = [f for f, g in zip(human.base()[2], human.base()[4]) if g == "body"]
    return clear_of(BVHTree.FromPolygons(v.tolist(), faces), 5.4, 0.025)


def dressed(spec, v, keep, real):
    worn = [{"name": name, "tint": spec.get("cloth"), "dye": spec.get("dye")} for name in spec["clothes"]]
    if spec["male"] < 0.5:
        r = random.Random("wear " + spec["id"][:-2])
        w = LOOK["real"]["wear"]
        look = r.choice(w["women"])
        worn = [{"name": look["jacket"], "without": look["without"], "tint": tuple(r.choice(w["jackets"])), "over": True}] if "jacket" in look else []
        if "shirt" in look:
            worn.append({"name": look["jacket"], "only": look["shirt"]})
        if "top" in look:
            worn.append({"name": look["top"], "tint": tuple(r.choice(w["colours"])), "under": "jacket" in look})
    if spec["male"] > 0.5 and spec.get("extra") != "cap" and spec["clothes"][0] in LOOK["real"]["wear"]["suits"]:
        r = random.Random("wear " + spec["id"][:-2])
        w = LOOK["real"]["wear"]
        look = r.choice(w["men"])
        tie, plain = look["tie"], r.random() < w["open"]
        worn = [{"name": look["suit"], "without": tie, "dye": spec["dye"]}]
        if not plain:
            worn.append({"name": look["suit"], "only": tie, "tint": tuple(r.choice(w["ties"]))})
    rest, around = human.base()[0], round_neck(v)
    for x in worn:
        o, f = fitted("clothes", x["name"], v, "cloth", x.get("tint"), 0.85, relief=0.2, range_=(0.0, 1.0, 0.35, 1.25) if x.get("tint") else (0.0, 0.55, 0.35, 1.9), thread=real, without=x.get("without", ()), only=x.get("only", ()), turned=under_jacket if x.get("under") else around)
        if x.get("dye"):
            hue, sat, val = x["dye"]
            recolor(o.data.materials[0], hue, min(sat, 0.28), val)
        for i in f.delete:
            if not (x.get("over") and x["without"] and abs(rest[i, 0]) < 1.0 and rest[i, 1] > 4.6) or len(worn) < 2:
                keep[i] = False


def woven(m, scale=95.0, strength=0.35):
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    where = t.nodes.new("ShaderNodeTexCoord")
    total = None
    for turn in (0.785, -0.785):
        turned = t.nodes.new("ShaderNodeMapping")
        turned.inputs["Rotation"].default_value = (0.0, turn, 0.0)
        t.links.new(where.outputs["Object"], turned.inputs["Vector"])
        wave = t.nodes.new("ShaderNodeTexWave")
        wave.inputs["Scale"].default_value, wave.inputs["Distortion"].default_value, wave.inputs["Detail"].default_value = scale / 3, 0.6, 1.0
        t.links.new(turned.outputs[0], wave.inputs["Vector"])
        if total is None:
            total = wave.outputs["Fac"]
        else:
            add = t.nodes.new("ShaderNodeMath")
            add.operation = "MAXIMUM"
            t.links.new(total, add.inputs[0])
            t.links.new(wave.outputs["Fac"], add.inputs[1])
            total = add.outputs[0]
    n = t.nodes.new("ShaderNodeBump")
    n.inputs["Strength"].default_value, n.inputs["Distance"].default_value = strength, 0.004
    t.links.new(total, n.inputs["Height"])
    links = b.inputs["Normal"].links
    if links:
        t.links.new(links[0].from_socket, n.inputs["Normal"])
    t.links.new(n.outputs[0], b.inputs["Normal"])
    b.inputs["Sheen Weight"].default_value, b.inputs["Sheen Roughness"].default_value = 0.12, 0.4


def hair_material(color, ash=0.0, real=False, kind="hair"):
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
    out = x.outputs[2]
    if real:
        value = t.nodes.new("ShaderNodeMath")
        value.operation = "FRACT"
        by = t.nodes.new("ShaderNodeMath")
        by.operation = "MULTIPLY"
        by.inputs[1].default_value = 57.31
        t.links.new(info.outputs["Random"], by.inputs[0])
        t.links.new(by.outputs[0], value.inputs[0])
        out = scaled(t, out, ramp(t, value.outputs[0], 0.0, 1.0, 0.55, 1.35))
        b.inputs["Roughness"].default_value, b.inputs["Radial Roughness"].default_value = 0.36, 0.55
    t.links.new(out, b.inputs["Color"])
    t.links.new(b.outputs[0], t.nodes["Material Output"].inputs["Surface"])
    mark(m, kind)
    return m


class Skin:
    def __init__(self, v, faces, uvs, keep, level):
        rest = human.base()[0]
        pairs = [(f, u) for f, u in zip(faces, uvs) if all(keep[i] for i in f) and rest[f, 1].max() > 4.4]
        used = np.unique([i for f, _ in pairs for i in f])
        remap = np.full(len(v), -1)
        remap[used] = np.arange(len(used))
        me = bpy.data.meshes.new("cage")
        me.from_pydata(v[used].tolist(), [], [[int(remap[i]) for i in f] for f, _ in pairs])
        me.uv_layers.new(name="uv").data.foreach_set("uv", human.base()[1][[i for _, u in pairs for i in u]].astype(np.float32).ravel())
        for name, value in (("rest", rest[used]), ("lips", lips()[used])):
            me.attributes.new(name, "FLOAT_VECTOR", "POINT").data.foreach_set("vector", value.astype(np.float32).ravel())
        o = bpy.data.objects.new("cage", me)
        bpy.context.collection.objects.link(o)
        m = o.modifiers.new("fine", "SUBSURF")
        m.levels = m.render_levels = level
        fine = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
        read = lambda items, name, n: self.read(items, name, n)
        self.p = read(fine.vertices, "co", 3)
        self.q = read(fine.attributes["rest"].data, "vector", 3)
        self.lips = read(fine.attributes["lips"].data, "vector", 3)
        self.uv = read(fine.uv_layers[0].data, "uv", 2)
        index = np.empty(len(fine.loops), np.int32)
        fine.loops.foreach_get("vertex_index", index)
        self.f = index.reshape(-1, 4)
        o.to_mesh_clear()
        bpy.data.objects.remove(o)
        self.settle()

    @staticmethod
    def read(items, name, n):
        a = np.empty(len(items) * n, np.float32)
        items.foreach_get(name, a)
        return a.reshape(-1, n).astype(float)

    def settle(self):
        p = self.p[self.f]
        n = np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 1])
        self.area = np.linalg.norm(n, axis=1) / 2
        self.n = np.zeros_like(self.p)
        for k in range(4):
            np.add.at(self.n, self.f[:, k], n)
        self.n = growth.unit(self.n)
        self._tree = None

    @property
    def tree(self):
        if self._tree is None:
            self._tree = BVHTree.FromPolygons(self.p.tolist(), self.f.tolist())
        return self._tree

    def roots(self, r, density, n):
        chance = self.area * np.maximum(density(self.q[self.f].mean(1)), 0)
        face = r.choice(len(self.f), n, p=chance / chance.sum())
        a, b = r.random((2, n))
        w = np.stack([(1 - a) * (1 - b), a * (1 - b), a * b, (1 - a) * b], 1)[..., None]
        blend = lambda x: (x[self.f[face]] * w).sum(1)
        q = blend(self.q)
        return blend(self.p), growth.unit(blend(self.n)), q, density(q)

    def lay(self, material, values):
        me = bpy.data.meshes.new("body")
        me.vertices.add(len(self.p))
        me.loops.add(self.f.size)
        me.polygons.add(len(self.f))
        me.vertices.foreach_set("co", place(self.p).astype(np.float32).ravel())
        me.loops.foreach_set("vertex_index", self.f.ravel())
        me.polygons.foreach_set("loop_start", np.arange(0, self.f.size, 4, dtype=np.int32))
        me.update(calc_edges=True)
        me.polygons.foreach_set("use_smooth", np.ones(len(self.f), bool))
        me.uv_layers.new(name="uv").data.foreach_set("uv", self.uv.astype(np.float32).ravel())
        for name, value in {"rest": self.q, "lips": self.lips, **values}.items():
            flat = value.ndim == 1
            me.attributes.new(name, "FLOAT" if flat else "FLOAT_VECTOR", "POINT").data.foreach_set("value" if flat else "vector", value.astype(np.float32).ravel())
        me.materials.append(material)
        o = bpy.data.objects.new("body", me)
        bpy.context.collection.objects.link(o)
        return o


def fibres(pts, radius, material, thin=0.75, sizes=None):
    n, steps = pts.shape[:2]
    if not n:
        return
    t = np.linspace(0, 1, steps)
    c = bpy.data.hair_curves.new("strands")
    c.add_curves([steps] * n)
    c.position_data.foreach_set("vector", place(pts.reshape(-1, 3)).astype(np.float32).ravel())
    thick = radius * (1 - thin * t ** 2)[None] * (np.ones(n) if sizes is None else sizes)[:, None]
    if "radius" not in c.attributes:
        c.attributes.new("radius", "FLOAT", "POINT")
    c.attributes["radius"].data.foreach_set("value", thick.astype(np.float32).ravel())
    c.materials.append(material)
    o = bpy.data.objects.new("strands", c)
    bpy.context.collection.objects.link(o)


def strands(skin, density, flow, count, material, radius, seed, spread, curl=0.0, clump=0.0, guides=2600, steps=7, stray=0.0):
    r = np.random.default_rng(seed)
    at, nn, q, _ = skin.roots(r, density, guides)
    lines = np.zeros((len(at), steps, 3))
    lines[:, 0] = at - nn * 0.01
    here, norm = at.copy(), nn.copy()
    for k in range(1, steps):
        d, length, lift = flow(q, norm)
        d = growth.unit(d - norm * (d * norm).sum(1, keepdims=True))
        go = here + d * (length * (1 - lift) / (steps - 1))[:, None]
        for i in range(len(go)):
            co, no, f, _ = skin.tree.find_nearest(go[i])
            if co is not None:
                here[i], n2 = co, np.array(no)
                norm[i] = n2 if n2 @ norm[i] > 0 else -n2
                q[i] = skin.q[skin.f[f]].mean(0)
        t = k / (steps - 1)
        lines[:, k] = here + norm * (length * lift * math.sin(t * math.pi * 0.62))[:, None]
    kd = KDTree(len(at))
    for i, a in enumerate(at):
        kd.insert(a, i)
    kd.balance()
    at2, nn2, _, g2 = skin.roots(r, density, count)
    close = np.array([[x[1] for x in kd.find_n(a, 3)] for a in at2])
    far = np.linalg.norm(at[close] - at2[:, None], axis=2) + 1e-3
    share = (1 / far) / (1 / far).sum(1, keepdims=True)
    away = lines[close] - lines[close][:, :, :1]
    shape = (away * share[..., None, None]).sum(1)
    full = 0.35 + 0.65 * np.clip(g2 * 1.6, 0, 1)
    size = r.uniform(0.72, 1.08, len(at2)) * full
    t = np.linspace(0, 1, steps)
    wild = r.normal(0, spread, (len(at2), 3)) * np.where(r.random(len(at2)) < stray, 2.6, 1.0)[:, None]
    pts = (at2 - nn2 * 0.01)[:, None] + shape * size[:, None, None] + wild[:, None] * (t ** 1.5)[None, :, None]
    if clump:
        heads = r.choice(len(at2), max(len(at2) // 45, 1), replace=False)
        kd = KDTree(len(heads))
        for i, a in enumerate(at2[heads]):
            kd.insert(a, i)
        kd.balance()
        mine = heads[np.array([kd.find(a)[1] for a in at2])]
        pts = pts + (pts[mine] - pts) * (clump * r.uniform(0.2, 1.0, len(at2)))[:, None, None] * (t ** 1.4)[None, :, None]
    if curl:
        phase = r.uniform(0, math.tau, (len(at2), 1, 3))
        pts = pts + curl * (t[None, :, None] ** 0.6) * np.sin(phase + t[None, :, None] * r.uniform(5, 9, (len(at2), 1, 3)))
    fibres(pts, radius, material, sizes=0.6 + 0.4 * full)


LINE, REAL = 7.88, False


def scalp(style, b, rough=0.0, seed=0, burns=False):
    x, y, z = np.abs(b[:, 0]), b[:, 1], b[:, 2]
    if rough:
        y = y + rough * (flesh.noise(b * 7.0, seed) + 0.6 * flesh.noise(b * 26.0, seed + 1)) + 0.4 * rough * np.sign(b[:, 0])
    line = LINE + (0.07 * soft(x, 0.08, 0.36) - 0.60 * soft(x, 0.36, 0.70) if rough else 0.10 * soft(x, 0.15, 0.45) - 0.55 * soft(x, 0.45, 0.66))
    if style == "receding":
        line += 0.065 + 0.055 * soft(x, 0.05, 0.42) if rough else 0.24 * soft(x, 0.08, 0.36) * soft(0.62 - x, 0.0, 0.2)
    top = soft(y, line - 0.05, line + 0.16) if rough else soft(y, line - 0.03, line + 0.09)
    if rough and style == "receding":
        top = top * (1 - 0.45 * soft(z, 0.2, 0.9))
    side = soft(-z, -0.52, -0.24) * soft(y, 6.74 + 0.28 * soft(z, -0.2, 0.3), 7.12 + 0.28 * soft(z, -0.2, 0.3)) if rough else soft(-z, -0.42, -0.30) * soft(y, 6.78 + 0.28 * soft(z, -0.2, 0.3), 7.05 + 0.28 * soft(z, -0.2, 0.3))
    w = np.where(z > 0.35, top * soft(y, 7.3, 7.5), np.maximum(side, top * (y > 7.5)))
    if burns:
        w = np.maximum(w, 0.85 * soft(z, 0.56, 0.64) * soft(-z, -0.86, -0.74) * soft(x, 0.60, 0.66) * soft(y, 7.00, 7.22) * soft(-y, -7.62, -7.50))
    ear = (x > 0.70) & (y < 7.62) & (y > 6.95) & (z > -0.05) & (z < 0.55)
    w = np.where(ear, 0, w)
    if style == "ring":
        w = w * soft(-y, -7.95, -7.68) * (1 - soft(z, 0.30, 0.50) * soft(-x, -0.64, -0.54) * (y > 7.3))
    if style == "crown":
        w = w * (1 - 0.92 * np.exp(-((b[:, 0] / 0.42) ** 2 + ((z + 0.05) / 0.55) ** 2) ** 2) * (y > 7.9))
    return w


def combed(style, part, tight, real=False):
    v = human.base()[0][:13380]
    top = v[:, 1].max()
    mid = v[v[:, 1] > top - 1.0][:, 2].mean()
    long = {"buzz": 0.055, "short": 0.36, "receding": 0.34, "crown": 0.22, "ring": 0.16}[style]
    near = {"buzz": 0.05, "short": 0.15, "receding": 0.15, "crown": 0.14, "ring": 0.15}[style]
    if real:
        long *= 0.85
    if tight:
        long, near = min(long, 0.15), min(near, 0.09)

    def flow(p, n):
        up = soft(p[:, 1], top - 1.0, top - 0.5)
        if real:
            up = np.maximum(up, soft(p[:, 2], 0.35, 0.55) * soft(-np.abs(p[:, 0]), -0.62, -0.42) * soft(p[:, 1], LINE - 0.30, LINE - 0.12))
        one = np.ones(len(p))
        if style == "short":
            over = np.stack([np.where(p[:, 0] * part > -0.30, part * 0.95, -part * 0.6), 0 * one, -0.55 * one], 1)
        else:
            over = np.stack([p[:, 0] * 0.25, 0 * one, -one], 1)
        down = np.stack([0 * one, -one, np.where(p[:, 2] > mid, -0.55, -0.15)], 1)
        d = over * up[:, None] + down * (1 - up)[:, None]
        length = long * up + near * (1 - up)
        if real:
            length = length * (1 - 0.55 * soft(p[:, 2], 0.50, 0.62) * soft(-p[:, 1], -7.55, -7.35))
        lift = 0.75 * one if style == "buzz" or tight else (0.15 if real else 0.24) * up + (0.09 if real else 0.12) * (1 - up)
        return d, length, lift

    return flow


def grown(style):
    v = human.base()[0][:13380]
    chin = v[(np.abs(v[:, 0]) < 0.1) & (v[:, 2] > 0.9)][:, 1].min()
    n = {"stubble": 0.035, "moustache": 0.15, "goatee": 0.20, "short": 0.14, "full": 0.42}[style]
    n = 0.115 if REAL and style == "goatee" else n

    def flow(p, norm):
        x = p[:, 0]
        lip = np.exp(-((p[:, 1] - chin - 0.72) / 0.10) ** 2) * (np.abs(x) < 0.42)
        d = np.stack([np.sign(x) * 0.9 * lip - x * 0.35 * (1 - lip), -np.ones(len(p)), 0.10 * np.ones(len(p))], 1)
        low = soft(chin + 0.55 - p[:, 1], 0.0, 0.7)
        length = n * (0.55 + 0.45 * low) * (1 - lip) + min(n, 0.115) * lip
        free = 0.50 * np.clip(-norm[:, 1], 0, 1) if REAL and style != "stubble" else 0.0
        return d, length, np.full(len(p), 0.55 if style == "stubble" else 0.30) + free

    return flow


def handlebar(b):
    x, y = np.abs(b[:, 0]), b[:, 1]
    tall = 0.052 - 0.022 * soft(x, 0.12, 0.40)
    away = np.sqrt((x / 0.42) ** 6 + ((y - 6.762 + 0.085 * soft(x, 0.10, 0.42)) / tall) ** 2) + 0.20 * flesh.noise(b * 21.0, 3)
    return soft(-away, -1.15, -0.45) * (1 - 0.30 * np.exp(-((x / 0.022) ** 2))) * soft(b[:, 2], 0.8, 1.0)


def moustache(b):
    x, y = np.abs(b[:, 0]), b[:, 1]
    tall = 0.054 - 0.026 * soft(x, 0.10, 0.30)
    away = np.sqrt((x / 0.315) ** 4 + ((y - 6.768 + 0.030 * soft(x, 0.12, 0.32)) / tall) ** 2) + 0.20 * flesh.noise(b * 21.0, 3)
    return soft(-away, -1.15, -0.45) * (1 - 0.40 * np.exp(-((x / 0.028) ** 2))) * soft(b[:, 2], 0.8, 1.0)


def neckline(x, y, z):
    jaw, back = np.interp(x, [0.0, 0.33, 0.58, 0.70], [6.17, 6.33, 6.56, 6.78]), np.interp(x, [0.0, 0.33, 0.58, 0.70], [0.98, 0.90, 0.64, 0.36])
    return np.maximum(soft(z, back - 0.04, back + 0.14), soft(y, jaw - 0.02, jaw + 0.05))


def spread(skin, density):
    return float((skin.area * density(skin.q[skin.f].mean(1))).sum())


def whiskers(style, b):
    x, y, z = np.abs(b[:, 0]), b[:, 1], b[:, 2]
    f = soft(z, 0.05, 0.25)
    cheek = y - 0.55 * soft(x, 0.34, 0.74)
    if REAL and style in ("short", "full"):
        cheek = cheek + 0.055 * flesh.noise(b * 6.0, 11) + 0.035 * flesh.noise(b * 19.0, 12)
    jaw = f * (soft(-cheek, -6.80, -6.52) ** 1.6 if REAL and style in ("short", "full") else soft(-cheek, -6.74, -6.60)) * soft(y, 6.02, 6.16)
    lips = np.exp(-np.minimum((x / 0.27) ** 4 + ((y - 6.60) / 0.118) ** 4, 60))
    lip = np.exp(-np.minimum((x / 0.32) ** 6 + ((y - 6.765) / 0.055) ** 4, 60)) * soft(z, 0.8, 1.0)
    if REAL:
        jaw, lip = jaw * neckline(x, y, z), handlebar(b) if style == "moustache" else moustache(b - np.array([0.0, 0.010, 0.0]) * soft(x, 0.0, 0.05)[:, None])
        lips = np.exp(-np.minimum((x / 0.30) ** 4 + ((y - 6.60) / 0.125) ** 4, 60))
    if style == "moustache":
        w = lip
    elif style == "goatee":
        wide = 0.17 + 0.09 * soft(y, 6.25, 6.50) if REAL else 0.25
        w = np.maximum(lip, jaw * ((1 - lips) if REAL else soft(-y, -6.50, -6.42)) * soft(-x, -wide, -wide + 0.10) * soft(z, 0.95, 1.15))
    else:
        w = np.maximum(jaw * (1 - lips) * (1 - 0.35 * soft(x, 0.42, 0.62)), lip)
    w = np.where((x > 0.70) & (y > 6.90) & (z > -0.05) & (z < 0.55) | (x > 0.69) & (y > 6.70) & (z < 0.62), 0, w)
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
    for name in ("base", "extra", "mark", "lips", "beard"):
        l.aovs.add().name = name
    s.cycles_curves.shape = "RIBBONS"
    return s


def gather(path, about, only=None):
    wanted = {"Combined": "beauty", "Diffuse Color": "color", "Diffuse Direct": "direct", "Diffuse Indirect": "bounce", "Normal": "normal", "Depth": "depth", "base": "base", "extra": "extra", "mark": "mark", "lips": "lips", "beard": "beard"}
    f = oiio.ImageInput.open(path)
    out, part = {}, 0
    while f.seek_subimage(part, 0):
        a = f.read_image(part, 0, 0, f.spec().nchannels, "half")
        names = f.spec().channelnames
        for name, key in wanted.items():
            chans = [k for k, n in enumerate(names) if f".{name}." in "." + n]
            if chans and (only is None or key in only):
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


def seated(v, gaze):
    (sy, sl), (cy, cl) = np.sin(gaze), np.cos(gaze)
    turn = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]) @ np.array([[1, 0, 0], [0, cl, sl], [0, -sl, cl]])
    return [(None, *bones.seat(v, side), turn) for side in (0, 1)]


def sockets(v, camera):
    f = fit_of(os.path.join(human.PACKS, "eyes/high-poly/high-poly.mhclo"))
    p = f.place(v)[: len(f.mesh()[0])]
    most = math.radians(LOOK["pose"]["gaze"])
    out = []
    for side in (p[:, 0] > 0, p[:, 0] <= 0):
        q = p[side]
        lo, hi = q.min(0), q.max(0)
        c = np.array([(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, hi[2] - (hi[1] - lo[1]) / 2])
        now, ahead = POSE(np.stack([c, c + [0, 0, 0.1]]))
        d, f = camera - now, ahead - now
        aim = lambda a: (math.atan2(a[0], a[2]), math.atan2(a[1], math.hypot(a[0], a[2])))
        (ya, pa), (yb, pb) = aim(d), aim(f)
        yaw, lift = max(-most, min(most, ya - yb)), max(-most, min(most, pa - pb))
        cy, sy, cl, sl = math.cos(yaw), math.sin(yaw), math.cos(lift), math.sin(lift)
        out.append((side, c, (hi[1] - lo[1]) / 2, np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]) @ np.array([[1, 0, 0], [0, cl, sl], [0, -sl, cl]])))
    return out


def gaze(eyes):
    def turned(p):
        out = p.copy()
        for side, c, _, turn in eyes:
            out[side] = (p[side] - c) @ turn.T + c
        return out

    return turned


def ball_material(path, grade, age, dim=1.0):
    m, t, b = base_material("ball", "eye", 0.20, 0.35)
    i = picture(t, path)
    i.interpolation = "Cubic"
    h = t.nodes.new("ShaderNodeHueSaturation")
    for k, x in zip(("Hue", "Saturation", "Value"), grade):
        h.inputs[k].default_value = x
    t.links.new(i.outputs["Color"], h.inputs["Color"])
    tone = t.nodes.new("ShaderNodeAttribute")
    tone.attribute_name = "tone"
    where = t.nodes.new("ShaderNodeNewGeometry")
    n = t.nodes.new("ShaderNodeTexNoise")
    n.inputs["Scale"].default_value, n.inputs["Detail"].default_value, n.inputs["Distortion"].default_value = 16.0, 3.0, 1.2
    t.links.new(where.outputs["Position"], n.inputs["Vector"])
    white = blend(t, ramp(t, tone.outputs["Fac"], 0.15, 0.85, 0.0, 1.0), tuple(k * dim for k in (0.43, 0.405, 0.38 - 0.04 * age)), tuple(k * dim for k in (0.32, 0.18, 0.155)))
    veins = t.nodes.new("ShaderNodeMath")
    veins.operation = "MULTIPLY"
    t.links.new(ramp(t, n.outputs[0], 0.50, 0.53, 0.0, 1.0), veins.inputs[0])
    t.links.new(ramp(t, n.outputs[0], 0.56, 0.53, 0.0, 0.40), veins.inputs[1])
    white = blend(t, veins.outputs[0], white, (0.45, 0.12, 0.10))
    t.links.new(blend(t, ramp(t, tone.outputs["Fac"], 0.002, 0.05, 0.0, 1.0), h.outputs[0], white), b.inputs["Base Color"])
    t.links.new(ramp(t, tone.outputs["Fac"], 0.002, 0.05, 0.0, 0.35), b.inputs["Specular IOR Level"])
    b.inputs["Subsurface Weight"].default_value = 0.25
    b.inputs["Subsurface Radius"].default_value = (1.0, 0.5, 0.4)
    b.inputs["Subsurface Scale"].default_value = 0.012
    return m


def blend(t, by, a, b):
    x = t.nodes.new("ShaderNodeMix")
    x.data_type = "RGBA"
    if isinstance(by, float):
        x.inputs[0].default_value = by
    else:
        t.links.new(by, x.inputs[0])
    for k, c in ((6, a), (7, b)):
        if isinstance(c, tuple):
            x.inputs[k].default_value = (*c, 1)
        else:
            t.links.new(c, x.inputs[k])
    return x.outputs[2]


def clear_material(name, rough, ior, color=(1.0, 1.0, 1.0)):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Transmission Weight"].default_value, b.inputs["Roughness"].default_value, b.inputs["IOR"].default_value = 1.0, rough, ior
    see, ray, mix = t.nodes.new("ShaderNodeBsdfTransparent"), t.nodes.new("ShaderNodeLightPath"), t.nodes.new("ShaderNodeMixShader")
    t.links.new(ray.outputs["Is Shadow Ray"], mix.inputs[0])
    t.links.new(b.outputs[0], mix.inputs[1])
    t.links.new(see.outputs[0], mix.inputs[2])
    t.links.new(mix.outputs[0], t.nodes["Material Output"].inputs["Surface"])
    return m


def living_eyes(spec, skin, eyes, r):
    grade = LOOK["iris"][spec["eyes"]]
    if max(spec["race"].get(k, 0) for k in ("asian", "african")) > 0.7:
        grade = LOOK["real"]["dark"]
    white = ball_material(os.path.join(human.PACKS, "eyes/materials", spec["eyes"] + "_eye.png"), grade, max(spec["age"] - 40, 0) / 31, 0.58 if "african" in spec["skin"] else 1.0)
    glass, wet = clear_material("cornea", 0.0, 1.376), clear_material("tear", 0.03, 1.34, (1.0, 0.93, 0.91))
    pink, _, b = base_material("caruncle", "eye", 0.18, 0.6)
    b.inputs["Base Color"].default_value = (0.42, 0.16, 0.13, 1) if "african" not in spec["skin"] else (0.30, 0.12, 0.10, 1)
    woman = spec["male"] < 0.5
    dark = plain_hair((0.012, 0.009, 0.008) if spec["age"] < 60 or woman else (0.05, 0.04, 0.035))
    for _, c, radius, turn in eyes:
        ball, cornea = growth.eyeball(c, radius, turn, LOOK["real"]["iris"] / radius)
        for (v, f, uv, tone), m in ((ball, white), (cornea, glass)):
            o, _ = build("ball", v, f, uv, f, m, smooth=0)
            o.data.attributes.new("tone", "FLOAT", "POINT").data.foreach_set("value", tone.astype(np.float32))
        rims = growth.lids(skin.tree, c, radius)
        for name, upper in (("up", True), ("low", False)):
            rim = rims[name]
            if len(rim) < 8:
                continue
            if not upper:
                inward = growth.unit(c - rim[2:-2]) * np.array([0.0, 0.0, 1.0])
                tube(rim[2:-2] + inward * 0.010 + np.array([0, 0.002, 0]), 0.0050, wet, False)
            many = (170 if woman else 110) if upper else (70 if woman else 45)
            fibres(growth.lashes(rim + np.array([0, 0.002 if upper else -0.002, 0.004]), c, r, many, (0.072 if woman else 0.050) if upper else 0.030, upper), 0.0011, dark, 0.85)
        inner = min((rims["low"], rims["up"]), key=lambda k: np.abs(k[:, 0]).min() if len(k) else 9)
        if len(inner):
            at = inner[np.abs(inner[:, 0]).argmin()]
            lump = growth.revolve([(0.020 * math.sin(a), 0.016 * math.cos(a), 0, 0) for a in np.linspace(0, math.pi, 9)], at + np.array([0.012 * np.sign(at[0]), 0.0, -0.022]), np.eye(3), 16)
            build("caruncle", lump[0], lump[1], lump[2], lump[1], pink, smooth=1)


def plain_hair(color):
    return hair_material(color, 0.0)


def living_skin(spec, path, second, grade):
    m, t, b = base_material("skin", "skin", 0.5, 0.42)
    out = picture(t, path).outputs["Color"]
    if second:
        out = blend(t, float(spec["skin_mix"]), out, picture(t, second).outputs["Color"])
    t.links.new(out, b.inputs["Base Color"])
    recolor(m, *grade)
    graded = b.inputs["Base Color"].links[0].from_socket

    def held(name):
        a = t.nodes.new("ShaderNodeAttribute")
        a.attribute_name = name
        return a.outputs["Vector"], a.outputs["Fac"]

    x = t.nodes.new("ShaderNodeVectorMath")
    x.operation = "MULTIPLY"
    t.links.new(graded, x.inputs[0])
    t.links.new(held("tint")[0], x.inputs[1])
    rest = held("rest")[0]

    def cells(scale, feature):
        n = t.nodes.new("ShaderNodeTexVoronoi")
        n.feature = feature
        n.inputs["Scale"].default_value = scale
        t.links.new(rest, n.inputs["Vector"])
        return n.outputs["Distance"]

    def sums(op, a, b_):
        n = t.nodes.new("ShaderNodeMath")
        n.operation = op
        for k, y in enumerate((a, b_)):
            if isinstance(y, float):
                n.inputs[k].default_value = y
            else:
                t.links.new(y, n.inputs[k])
        return n.outputs[0]

    pit = ramp(t, cells(74.0, "F1"), 0.05, 0.42, 0.0, 1.0)
    pit = sums("MULTIPLY", pit, held("pore")[1])
    weave = ramp(t, cells(120.0, "DISTANCE_TO_EDGE"), 0.0, 0.22, 0.0, 1.0)
    n = t.nodes.new("ShaderNodeTexNoise")
    n.inputs["Scale"].default_value, n.inputs["Detail"].default_value = 38.0, 4.0
    t.links.new(rest, n.inputs["Vector"])
    height = sums("ADD", sums("ADD", pit, sums("MULTIPLY", weave, 0.45)), sums("MULTIPLY", n.outputs[0], 1.4))
    bump(t, b, height, 1.0, LOOK["real"]["relief"])
    t.links.new(sums("ADD", held("gloss")[1], ramp(t, n.outputs[0], 0.3, 0.7, -0.05, 0.05)), b.inputs["Roughness"])
    t.links.new(scaled(t, x.outputs[0], ramp(t, pit, 0.0, 0.6, 0.93, 1.0)), b.inputs["Base Color"])
    b.subsurface_method = "RANDOM_WALK_SKIN"
    b.inputs["Subsurface Weight"].default_value = 1.0
    b.inputs["Subsurface Radius"].default_value = (1.0, 0.36, 0.19)
    b.inputs["Subsurface Scale"].default_value = LOOK["real"]["scatter"]
    b.inputs["Coat Weight"].default_value, b.inputs["Coat Roughness"].default_value = 0.05, 0.24
    return m


def room(s, spec, r, yaw):
    c = LOOK["real"]
    name, turn, level = r.choice(c["rooms"])
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    t = w.node_tree
    e = t.nodes.new("ShaderNodeTexEnvironment")
    e.image = bpy.data.images.load(os.path.join(human.RAW, "rooms", name + ".hdr"), check_existing=True)
    px = np.empty(len(e.image.pixels), np.float32)
    e.image.pixels.foreach_get(px)
    px = px.reshape(e.image.size[1], e.image.size[0], 4)[..., :3]
    high = np.cos((np.arange(len(px)) + 0.5) / len(px) * math.pi - math.pi / 2)[:, None, None]
    for _ in range(4):
        mean = (px * high).sum((0, 1)) / (high.sum() * px.shape[1])
        px = np.minimum(px, mean.max() * c["glare"])
    full = np.ones((*px.shape[:2], 4), np.float32)
    full[..., :3] = px
    e.image.pixels.foreach_set(full.ravel())
    e.image.update()
    where, turned = t.nodes.new("ShaderNodeTexCoord"), t.nodes.new("ShaderNodeMapping")
    turned.inputs["Rotation"].default_value[2] = math.radians(turn) - yaw
    t.links.new(where.outputs["Generated"], turned.inputs["Vector"])
    t.links.new(turned.outputs[0], e.inputs["Vector"])
    x = t.nodes.new("ShaderNodeVectorMath")
    x.operation = "MULTIPLY"
    x.inputs[1].default_value = tuple(1 / mean)
    t.links.new(e.outputs[0], x.inputs[0])
    h = t.nodes.new("ShaderNodeHueSaturation")
    h.inputs["Saturation"].default_value = 0.45
    t.links.new(x.outputs[0], h.inputs["Color"])
    t.links.new(h.outputs[0], t.nodes["Background"].inputs[0])
    t.nodes["Background"].inputs[1].default_value = c["world"]
    s.world = w
    return {"room": name, "turn": turn, "level": level, "mean": [float(k) for k in mean]}


def skin_file(name):
    d = os.path.join(human.PACKS, "skins", name)
    every = [x for x in sorted(os.listdir(d)) if x.lower().endswith((".png", ".jpg"))]
    return os.path.join(d, ([x for x in every if "diffuse" in x.lower()] or every)[0])


LOBE = 12206
TIED = ("back", "knot", "rows", "natural")


def brushed(q, seed, low=1.0):
    x, y, z = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    y = y + 0.014 * (flesh.noise(q * 5.0, seed) + 0.8 * flesh.noise(q * 26.0, seed + 1))
    line = LINE - 0.08 * low + 0.02 * soft(x, 0.05, 0.25) - 0.62 * soft(x, 0.20, 0.76)
    top = soft(y, line - 0.13, line + 0.30) ** 3.2
    side = soft(-z, -0.50, -0.20) * soft(y, 6.78 + 0.28 * soft(z, -0.2, 0.3), 7.14 + 0.28 * soft(z, -0.2, 0.3))
    w = np.where(z > 0.35, top * soft(y, 7.25, 7.5), np.maximum(side, top * soft(y, 7.4, 7.6)))
    return np.where((x > 0.70) & (y < 7.62) & (y > 6.95) & (z > -0.05) & (z < 0.55), 0, w)


def tied(spec, skin, color, ash, real, tight, r):
    style, seed, part = spec["hair"], spec["seed"], spec["part"]
    c = LOOK["real"]
    m = hair_material(color, ash, real)
    thin, many = (c["strand"], c["many"]) if real else (1.0, 1.0)
    rough = c["ragged"] * 0.6 if real else 0.0
    end = np.array([0.0, 8.40, -0.42] if style == "knot" else [0.0, 7.45, -0.95])
    turn = lambda q: np.arctan2(q[:, 0] + 0.05 * part, q[:, 1] - 7.35)
    ridge = lambda q: 0.5 + 0.5 * np.cos(turn(q) * math.tau / 0.185)

    def density(q):
        w = brushed(q, seed, 0.0 if style == "natural" else 1.0)
        return w * (0.03 + 0.97 * soft(ridge(q), 0.18, 0.55)) if style == "rows" else w

    def flow(q, n):
        one = np.ones(len(q))
        up = soft(q[:, 1], 7.5, 8.0)
        if style == "natural":
            return np.stack([q[:, 0] * 0.8, 0.5 * one, q[:, 2] * 0.4], 1), 0.15 + 0.11 * up, 0.80 * one
        go = end - q
        if style == "rows":
            go = np.stack([0 * one, -0.25 * one, -one], 1) + 0.4 * growth.unit(go)
            return go, 0.34 * one, 0.02 + 0.13 * ridge(q)
        return go, np.clip(np.linalg.norm(go, axis=1) * 1.05, 0.1, 0.80), 0.035 * one

    count, spread, curl, clump = {"natural": (150000, 0.012, 0.030, 0.0), "rows": (120000, 0.004, 0.006, 0.0)}.get(style, (150000, 0.006, 0.0, 0.18))
    strands(skin, density, flow, int(count * many), m, 0.0022 * thin, seed, spread, curl if tight else 0.0, clump, stray=0.015 if real else 0.0)
    if real and style != "natural":
        fine = lambda q: brushed(q + np.array([0.0, 0.03, 0.0]), seed + 3) ** 0.5 * (1 - soft(brushed(q, seed), 0.35, 0.80)) * soft(q[:, 2], 0.25, 0.45)
        strands(skin, fine, lambda q, n: (flow(q, n)[0], np.full(len(q), 0.30), np.full(len(q), 0.05)), 4500 if style != "rows" else 2500, hair_material(tuple(0.4 * k + 0.6 * 1.15 * sum(color) / 3 for k in color), ash, real), 0.0011 * thin, seed + 8, 0.010, 0.012 if tight else 0.0, stray=0.05)
    if style == "knot":
        bun(skin, end, 0.33 if real else 0.36, color, m, 0.0022 * thin, np.random.default_rng(seed + 6), 0.80 if real else 1.15)


def hull(p):
    def side(order):
        way = []
        for i in order:
            while len(way) > 1 and np.cross(np.append(p[way[-1]] - p[way[-2]], 0), np.append(p[i] - p[way[-2]], 0))[2] <= 0:
                way.pop()
            way.append(i)
        return way[:-1]

    order = np.lexsort((p[:, 1], p[:, 0]))
    return side(order) + side(order[::-1])


def wires(name, v, down, color):
    d = os.path.join(human.PACKS, "clothes", name)
    f = fit_of(os.path.join(d, next(x for x in sorted(os.listdir(d)) if x.endswith(".mhclo"))))
    ov, vt, faces, uvs, _ = f.mesh()
    p = down(f.place(v)[: len(ov)])
    middle = np.array([np.mean([vt[k] for k in u], 0) for u in uvs])
    glass = np.unique([i for a, m in zip(faces, middle) if m[0] > 0.5 and m[1] < 0.5 for i in a])
    m = plain("wire", color, 0.35, 0.6)
    for side in (-1, 1):
        q = p[glass][p[glass][:, 0] * side > 0]
        ring = q[hull(q[:, :2])]
        ring = np.concatenate([ring, ring[:1]])
        far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(ring, axis=0), axis=1))]
        ring = np.stack([np.interp(np.linspace(0, far[-1], 64, endpoint=False), far, ring[:, k]) for k in range(3)], 1)
        ring = (np.roll(ring, 1, 0) + 2 * ring + np.roll(ring, -1, 0)) / 4
        fibres(np.concatenate([ring, ring[:2]])[None], 0.0040, m, 0.0)


def framed(v, hinge, low):
    eye = v[bones.MARKS["outer"]]
    near = (np.abs(v[:bones.BODY, 1] - eye[1]) < 0.10) & (v[:bones.BODY, 2] > hinge - 0.30)
    face = np.abs(v[:bones.BODY][near, 0]).max()
    most, least = LOOK["real"]["frame"]

    def out(p):
        size = face * most / np.abs(p[p[:, 2] > hinge, 0]).max()
        size = 1 + (min(max(size, least), 1.0) - 1) * soft(p[:, 2], hinge - 0.60, hinge)
        return np.stack([p[:, 0] * size, p[:, 1] - low, p[:, 2]], 1)

    return out


def studs(v, seed, real):
    pick = np.random.default_rng(seed + 9)
    if pick.random() > 0.75 and real:
        return
    m = plain("stud", *(((0.70, 0.64, 0.56), 0.22) if pick.random() < 0.5 and real else ((0.75, 0.55, 0.22), 0.30, 1.0)))
    size = pick.uniform(0.020, 0.030) if real else 0.058
    a, b = np.meshgrid(np.linspace(0, math.pi, 14), np.linspace(0, math.tau, 20, endpoint=False), indexing="ij")
    ball = np.stack([np.sin(a) * np.cos(b), np.cos(a), np.sin(a) * np.sin(b)], -1)
    for side, i in ((1, LOBE), (-1, bones.other(LOBE))):
        lattice(v[i] + size * (ball + np.array([0.5 * side, -0.1, 0.6])), True, m, "stud")


def bun(skin, at, size, color, m, radius, r, high):
    near = np.argsort(np.linalg.norm(skin.q - at, axis=1))[:40]
    axis = growth.unit(skin.n[near].mean(0, keepdims=True) + np.array([[0.0, 0.9, 0.0]]))[0]
    c = skin.p[near].mean(0) + axis * size * high
    side = growth.unit(np.cross(axis, [1.0, 0.0, 0.0])[None])[0]
    other = np.cross(axis, side)
    a, b = np.meshgrid(np.linspace(0, math.pi, 24), np.linspace(0, math.tau, 40, endpoint=False), indexing="ij")
    ball = c + 0.93 * size * (np.sin(a)[..., None] * (np.cos(b)[..., None] * side + np.sin(b)[..., None] * other) + 0.78 * np.cos(a)[..., None] * axis)
    lattice(ball, True, plain_hair(tuple(0.35 * k for k in color)), "bun")
    n, steps = 26000, 9
    low, start = r.uniform(0.12, 0.97, n) * math.pi / 2 * 1.35, r.uniform(0, math.tau, n)
    t = np.linspace(0, 1, steps)
    coil = np.round(low / 0.33)
    b = start[:, None] + t[None] * r.uniform(0.7, 1.3, n)[:, None]
    a = low[:, None] + 0.10 * np.sin(b * 2 + coil[:, None] * 2.1) + 0.12 * t[None]
    puff = size * (1.0 + 0.05 * np.cos((a / 0.33) * math.tau) + r.normal(0, 0.012, n)[:, None])
    fibres(c + puff[..., None] * (np.sin(a)[..., None] * (np.cos(b)[..., None] * side + np.sin(b)[..., None] * other) + 0.78 * np.cos(a)[..., None] * axis), radius, m, 0.5)




def heads_of_hair(spec, skin, v, real, r):
    c = LOOK["real"]
    color = HAIR[spec["hair_color"]]
    tight = spec["race"].get("african", 0) > 0.9
    ash = 0.18 if spec["age"] > 50 and spec["hair_color"] in ("dark", "brown", "black") else 0.0
    woman = spec["male"] < 0.5
    thin = c["strand"] if real else 1.0
    many = c["many"] if real else 1.0
    cap = LOOK_TOP - (c["wrap"] if woman and spec["extra"] == "turban" else HAT_LOW[spec["extra"]]) if spec.get("extra") in HAT_LOW else None

    def under(w, q):
        return w if cap is None else w * soft(-(q[:, 1] - 0.10 * q[:, 2]), -cap, -cap + 0.12)

    if spec["hair"] in TIED:
        tied(spec, skin, color, ash, real, tight, r)
    elif spec["hair"] in ("short", "receding", "ring", "crown", "buzz"):
        style, cut = spec["hair"], "short" if spec["hair"] == "buzz" else spec["hair"]
        density = lambda q: under(scalp(cut, q, c["ragged"] if real else 0.0, spec["seed"], real and not woman), q)
        strands(skin, density, combed(style, spec["part"], tight, real), int((110000 if tight else 80000) * many), hair_material(color, ash, real), 0.0024 * thin, spec["seed"], 0.010 if style == "buzz" else 0.016, 0.020 if tight else 0.0, 0.0 if style == "buzz" or not real else 0.55, stray=0.015 if real else 0.0)
    elif spec["hair"]:
        if not real:
            fitted("hair", spec["hair"], bones.eased(spec, v), "hair", tuple(color), 0.45, True, 1, 0.3, turned=clear_of(skin.tree, 7.0, 0.08, 0.7), drop=over_eyes(spec, bones.eased(spec, v)))
        else:
            long_hair(spec, skin, v, color, ash)
    if spec["beard"]:
        density = lambda q: whiskers(spec["beard"], q)
        stubble = spec["beard"] == "stubble"
        if real:
            density = lambda q: np.clip(whiskers(spec["beard"], q) * (0.80 + 0.5 * flesh.noise(q * 9.0, spec["seed"]) * (1 - 0.8 * moustache(q))), 0, 1)
        count = int((18000 if stubble else 60000) * (many if not stubble else 1.2 if real else 1.0))
        if real:
            count = int(count * {"moustache": 0.85, "goatee": 0.8, "short": 0.7}.get(spec["beard"], 1.0) * spread(skin, density) / spread(skin, lambda q: whiskers("full", q)))
        strands(skin, density, grown(spec["beard"]), count, hair_material(tuple(k * 0.8 for k in color), ash + (0.24 if real and spec["age"] > 45 else 0.0), real, "stubble" if stubble else "hair"), 0.0021 * thin, spec["seed"] + 1, 0.02, 0.014 if tight else 0.0, 0.35 if real and not stubble else 0.0, stray=0.02 if real else 0.0)
    if real:
        seed = flesh.brow_seed(r, woman, spec["age"], bones.brow_line(v, skin.p, skin.q, spec))
        base = color if not woman else HAIR["dark" if spec["hair_color"] in ("grey", "white", "blond", "light") else spec["hair_color"]]
        if spec["hair_color"] in ("grey", "white"):
            base = (0.10, 0.09, 0.082) if not woman else (0.07, 0.050, 0.040)
        if not woman and spec["hair_color"] in ("light", "blond", "brown", "red"):
            base = tuple(0.45 * k + 0.55 * m for k, m in zip(base, (0.105, 0.078, 0.058)))
        old = max(spec["age"] - 45, 0) / 26
        strands(skin, lambda q: flesh.brow(q, woman, seed)[0], flesh.brow_flow(woman, seed, 0.082 if woman else 0.096 + 0.03 * old), 1500 if woman else 1350, hair_material(tuple(max(k * 1.6, low) if woman else k * 1.35 for k, low in zip(base, (0.0, 0.0, 0.0) if tight else (0.050, 0.034, 0.026))), 0.0 if woman else 0.30 * old, True), 0.0016 if woman else 0.0014, spec["seed"] + 2, 0.0075, clump=0.15, guides=900)
        down = lambda q: (0.25 + flesh.zones(q)["cheek"]) * soft(q[:, 1], 5.9, 6.2) * soft(q[:, 2], -0.2, 0.2) * soft(-q[:, 1], -8.0, -7.8)
        strands(skin, down, lambda q, n: (np.stack([np.sign(q[:, 0]) * 0.5, -np.ones(len(q)), -0.3 * np.ones(len(q))], 1), np.full(len(q), 0.017), np.full(len(q), 0.45)), 16000, hair_material((0.30, 0.22, 0.17) if not tight else (0.06, 0.04, 0.03), 0.0, True), 0.0003, spec["seed"] + 3, 0.004, guides=900)


LOOK_TOP = 8.4913


def front(q):
    x = np.abs(q[..., 0])
    return LINE + 0.07 * soft(x, 0.08, 0.36) - 0.60 * soft(x, 0.36, 0.70)


def settled(skin, p, snug, rim):
    out = p.copy()
    for i, a in enumerate(p):
        w = snug * float(human.smooth(a[1], 6.5, 7.3))
        co, n, f, _ = skin.tree.find_nearest(Vector(a)) if w else (None, None, None, None)
        if co is not None:
            q = skin.q[skin.f[f]].mean(0)
            near = float(np.exp(-(((q[1] - front(q)) / 0.16) ** 2)) * soft(q[2], 0.1, 0.5) * soft(-(a - np.array(co)) @ np.array(n), -0.30, -0.12))
            w = max(w, rim * near)
            away = a - np.array(co)
            far = np.linalg.norm(away)
            if away @ np.array(n) > 0 and far > 0.05:
                out[i] = np.array(co) + away * ((0.05 + (far - 0.05) * (1 - w)) / far)
    return out


def waved(pts, size, seed):
    q = pts.reshape(-1, 3)
    phase = q[:, 1] * math.tau / 0.46 + 5.0 * flesh.noise(q * np.array([1.6, 0.35, 1.6]), seed + 21)
    out = growth.unit(np.stack([q[:, 0], 0 * q[:, 0], q[:, 2] - np.median(q[:, 2])], 1) + 1e-6)
    along = np.stack([out[:, 2], 0 * q[:, 0], -out[:, 0]], 1)
    top = q[:, 1].max()
    grown = size * soft(top - q[:, 1], 0.40, 1.0)
    return (grown[:, None] * (along * np.sin(phase)[:, None] + out * (0.6 + 0.6 * np.cos(phase))[:, None])).reshape(pts.shape)


def over_eyes(spec, v):
    low = LOOK["real"]["long"]["fringe"].get(spec["hair"])
    if low is None:
        return None
    brow = v[bones.MARKS["outer"], 1] + low
    deep = v[bones.MARKS["outer"], 2] - 0.05
    return lambda p: (p[:, 1] < brow) & (p[:, 2] > deep) & (np.abs(p[:, 0]) < 0.62)


def thinned(pts, v, r, short, sparse):
    brow = v[bones.MARKS["outer"], 1] + 0.30
    root = v[:13380, 1].max() - 0.62
    front = soft(pts[..., 2], v[bones.MARKS["outer"], 2] - 0.10, v[bones.MARKS["outer"], 2] + 0.10) * soft(-np.abs(pts[..., 0]), -0.66, -0.46)
    out = pts.copy()
    cut = short * r.uniform(0.75, 1.25, len(pts))[:, None] + 0.05 * flesh.noise(np.stack([pts[:, -1, 0] * 5.0, 0 * pts[:, -1, 0], 0 * pts[:, -1, 0]], 1), 5)[:, None]
    low = np.clip(root - pts[..., 1], 0, None)
    out[..., 1] += low * cut * front
    lost = (front[:, -1] > 0.5) & (out[:, -1, 1] < brow + 0.30) & (r.random(len(pts)) < sparse)
    return out[~lost]


def thin_end(piece, v, drop):
    low = LOOK["real"]["long"]["bare"].get(piece)
    if piece in LOOK["real"]["long"]["thinned"]:
        outer = v[bones.MARKS["outer"]]
        return lambda p: (p[:, 1] < outer[1] + 0.62) & (p[:, 2] > outer[2] - 0.05) & (np.abs(p[:, 0]) < 0.66)
    return drop if low is None else lambda p: (p[:, 1] < v[bones.MARKS["menton"], 1] + low) | (drop(p) if drop else False)


def long_hair(spec, skin, v, color, ash):
    v = bones.eased(spec, v)
    piece = spec["hair"]
    d = os.path.join(human.PACKS, "hair", piece)
    f = fit_of(os.path.join(d, [x for x in sorted(os.listdir(d)) if x.endswith(".mhclo")][0]))
    ov, vt, faces, uvs, _ = f.mesh()
    snug = lambda p: settled(skin, p, LOOK["real"]["long"]["closer"].get(piece, LOOK["real"]["long"]["snug"]), LOOK["real"]["long"]["rim"])
    p = snug(f.place(v)[: len(ov)])
    drop = over_eyes(spec, v)
    gone = drop(p) if drop else np.zeros(len(p), bool)
    some = [i for i, a in enumerate(faces) if not gone[list(a)].any()]
    sheet = growth.Sheet(p, [faces[i] for i in some], [vt[uvs[i]] for i in some], f.look()["texture"])
    r = np.random.default_rng(spec["seed"])
    c = LOOK["real"]["long"]
    man = spec["male"] > 0.5
    if not man:
        fitted("hair", piece, v, "hair", tuple(k * (0.62 if spec["hair_color"] in ("grey", "white", "blond", "light") else 0.30) for k in color), 0.7, True, 1, 0.3, turned=snug, drop=thin_end(piece, v, drop))
    m = hair_material(color, ash, True)
    pts, t = growth.over_sheet(sheet, r, c["count"], c["length"], lift=c["lift"], wild=c["wild"], loose=c["loose"], lock=c["lock"])
    pts = growth.kept(sheet, pts, r, c["loose"])
    if spec.get("wave"):
        pts = pts + waved(pts, spec["wave"], spec["seed"])
    if piece in c["thinned"]:
        pts = thinned(pts, v, r, *c["thinned"][piece])
    fibres(pts, c["radius"], m, 0.6)
    strands(skin, lambda q: scalp("short", q, LOOK["real"]["ragged"], spec["seed"], man) * (man | (q[:, 1] < 8.36)), combed("receding" if man else "buzz", spec["part"], man, True), 90000 if man else 60000, m, c["radius"], spec["seed"] + 4, 0.010)
    if not man:
        rooted(spec, skin, sheet, color, ash, c)


def rooted(spec, skin, sheet, color, ash, c):
    rag = LOOK["real"]["ragged"]

    def density(q):
        up = q[:, 1] - front(q) + rag * (1.4 * flesh.noise(q * 6.0, spec["seed"] + 7) + 0.9 * flesh.noise(q * 24.0, spec["seed"] + 8))
        return soft(up, -0.10, 0.08) * soft(-up, -0.42, -0.20) * soft(q[:, 2], 0.05, 0.35) * soft(q[:, 1], 7.25, 7.45)

    some = np.nonzero((density(skin.q) > 0.02) & (skin.q[:, 2] > 0))[0]
    some = some[:: max(len(some) // 3000, 1)]
    if len(some) < 20:
        return
    found = [sheet.tree.find(skin.p[i]) for i in some]
    go = np.array([sheet.d[j] for _, j, _ in found])
    close = np.array([far for _, _, far in found])
    kd = KDTree(len(some))
    for k, i in enumerate(some):
        kd.insert(skin.q[i], k)
    kd.balance()

    def flow(q, n):
        at = np.array([kd.find(a)[1] for a in q])
        d = go[at] + np.stack([0.25 * np.sign(q[:, 0]), 0.35 * np.ones(len(q)), -0.75 * np.ones(len(q))], 1)
        return d, np.where(close[at] < 0.25, 0.30, 0.12), np.full(len(q), 0.10)

    strands(skin, density, flow, c["fine"], hair_material(tuple(k * 1.15 for k in color), ash, True), c["radius"] * 0.62, spec["seed"] + 5, 0.012, clump=0.25, guides=1600, stray=0.05)


def relaxed(v, goal, gaze):
    _, _, faces, uvs, groups = human.base()
    body = [(f, u) for f, u, g in zip(faces, uvs, groups) if g == "body"]
    whole = np.arange(len(v)) < bones.BODY
    more, near = [{"lid": 0.0, "under": 0.0} for _ in range(2)], None
    for turn in range(9):
        out = bones.lidded(v, goal, gaze, more)
        skin = Skin(out, [b[0] for b in body], [b[1] for b in body], whole & (np.abs(human.base()[0][:, 0]) < 0.9) & (human.base()[0][:, 1] > 6.6), 3)
        seen = []
        for side in (0, 1):
            rim = growth.lids(skin.tree, *bones.seat(out, side))
            x, y, _ = bones.iris(out, side, gaze)
            high, low = (float(np.interp(x, *line[np.argsort(line[:, 0])][:, :2].T)) for line in (rim["up"], rim["low"]))
            seen.append((100 * (high - y), 100 * (y - low)))
            for k, got in zip(("lid", "under"), seen[-1]):
                more[side][k] += (goal[k] - got) * (0.6 if turn else 0.8)
        off = max(abs(goal[k] - got) for s in seen for k, got in zip(("lid", "under"), s))
        if near is None or off < near[0]:
            near = off, out, seen
        if off < 0.12:
            break
    return near[1], [[round(float(100 * LOOK["real"]["iris"] - k), 2) for k in s] for s in near[2]]


def portrait(spec, path, name, size):
    global POSE, LINE, REAL
    mode = LOOK["modes"][name]
    real = REAL = bool(mode.get("real"))
    s = clear(mode)
    spec = human.directed(spec, LOOK)
    r = random.Random("skin " + spec["id"])
    look = LOOK["face"]
    v = human.person(spec, {**look, **LOOK["real"]["face"]})
    LINE = bones.hairline(spec, v) - (0.03 if real else 0.0)
    POSE = human.Pose(v, spec["turn"], spec["nod"], spec["roll"])
    c = {**LOOK["camera"], **(LOOK["real"]["camera"] if real else {})}
    c["drop"] -= c["hats"].get(spec.get("extra"), 0.0)
    aim = Vector((0.0, -POSE.pivot[2] - 0.1, POSE.top - c["drop"]))
    yaw = math.radians(spec["yaw"])
    at = aim + Vector((math.sin(yaw) * c["distance"], -math.cos(yaw) * c["distance"], c["rise"]))
    lens = np.array([at.x, at.z, -at.y])
    look_at = bones.glance(v, POSE, lens) if real else None
    if real:
        v, seen = relaxed(v, bones.lid_goals(spec), look_at)
    _, vt, faces, uvs, groups = human.base()
    keep = np.zeros(len(v), bool)
    keep[:13380] = True
    dressed(spec, v, keep, real)
    body = [(f, u) for f, u, g in zip(faces, uvs, groups) if g == "body"]
    bf, bu = [b[0] for b in body], [b[1] for b in body]
    skin = Skin(v, bf, bu, keep, 3 if real else 2)
    grade = LOOK["skins"].get(spec["skin"].rsplit("_", 1)[0], (0.5, 0.88, 1.0))
    files = skin_file(spec["skin"]), skin_file(spec["skin2"]) if spec.get("skin2") else None
    if real:
        woman, seed = spec["male"] < 0.5, spec["seed"] % 100000
        fair = 0.15 if "african" in spec["skin"] else 0.75 if "asian" in spec["skin"] else 1.0
        skin.p = skin.p + skin.n * (flesh.furrows(skin.q, spec["age"], woman, seed) * LOOK["real"]["furrow"] + flesh.lumps(skin.q, spec["age"], seed) * (0.55 if woman else 1.0))[:, None]
        skin.settle()
        shadow = np.zeros(len(skin.q))
        if woman and spec["hair"] in TIED:
            shadow = brushed(skin.q - np.array([0.0, 0.05, 0.0]), spec["seed"]) * (0.40 if spec["hair"] == "rows" else 0.7) * (1.0 if spec["hair_color"] in ("black", "dark") else 0.4)
        if not woman:
            shadow = whiskers("full", skin.q) * (0.75 if spec["beard"] else r.uniform(0.35, 0.75)) * (0.22 if spec["hair_color"] in ("white", "grey", "blond") else 1.0) * (0.6 if spec["race"].get("asian", 0) > 0.9 else 1.0)
            if spec["hair"]:
                shadow = np.maximum(shadow, scalp("short" if spec["hair"] == "buzz" or spec["hair"] not in ("short", "receding", "ring", "crown") else spec["hair"], skin.q, LOOK["real"]["ragged"], spec["seed"], True) * 0.9)
        skin.lay(living_skin(spec, *files, grade), {"tint": flesh.tints(skin.q, spec, fair, shadow, seed), "gloss": flesh.gloss(skin.q, spec, seed), "pore": flesh.pores(skin.q, spec)})
    else:
        skin.lay(skin_material(*files, spec["skin_mix"], grade), {})
    heads_of_hair(spec, skin, v, real, r)
    eyes = seated(v, look_at) if real else sockets(v, lens)
    if real:
        living_eyes(spec, skin, eyes, np.random.default_rng(spec["seed"]))
    else:
        color = HAIR[spec["hair_color"]]
        fitted("eyebrows", spec["brows"], v, "brow", tuple(k * (0.95 if spec["male"] < 0.5 else 0.7) for k in color), 0.8, True, 0)
        fitted("eyelashes", spec["lashes"], v, "lash", (0.01, 0.008, 0.007), 0.8, True, 0)
        e, _ = fitted("eyes", "high-poly", v, "eye", None, 0.06, True, 1, turned=gaze(eyes))
        for n in e.data.materials[0].node_tree.nodes:
            if n.type == "TEX_IMAGE":
                n.image = bpy.data.images.load(os.path.join(human.PACKS, "eyes/materials", spec["eyes"] + "_eye.png"))
        recolor(e.data.materials[0], *LOOK["iris"][spec["eyes"]])
        e.data.materials[0].node_tree.nodes["Principled BSDF"].inputs["IOR"].default_value = 2.0
    if spec["glasses"]:
        loose = real and spec["male"] < 0.5 and spec["hair"] and spec["hair"] not in TIED and spec["hair"] not in LOOK["real"]["ears"]
        hinge = v[bones.MARKS["outer"], 2] + 0.09
        frame = r.choice(LOOK["real"]["frames"]) if real else None
        bare = real and spec["glasses"] in LOOK["real"]["rimless"]
        down = framed(v, hinge, 0.05 if bare else 0.0) if real else None
        fitted("clothes", spec["glasses"], v, "glass", frame, 0.3, True, 0, drop=(lambda p: (p[:, 2] < hinge) & (np.abs(p[:, 0]) > 0.5)) if loose or real and spec.get("extra") == "ghutra" else None, range_=(0.0, 1.0, 0.8, 1.2) if real else (0.0, 0.55, 0.35, 1.9), lens=0.035 if real else 0.0, turned=down)
        if bare:
            wires(spec["glasses"], v, down, frame)
    extra = spec.get("extra")
    if spec["male"] < 0.5 and extra != "scarf":
        studs(v, spec["seed"], real)
    if extra == "cap":
        peaked_cap(v, spec["cap"], spec["band"])
    elif extra == "clerical":
        collar(v)
    elif extra == "turban":
        turban(v, spec["cap"], real, LOOK["real"]["wrap"] if spec["male"] < 0.5 else HAT_LOW["turban"])
    elif extra == "kufi":
        dome(v, spec["cap"], 0.64)
    elif extra in ("scarf", "ghutra"):
        scarf(v, bf, spec["cap"], extra == "ghutra", spec["seed"] if real else None)
    cam = bpy.data.cameras.new("cam")
    margin = mode.get("margin", 1.0)
    cam.lens, cam.sensor_width, cam.sensor_fit, cam.sensor_height = c["lens"], 36, "VERTICAL", c["height"] * margin
    co = bpy.data.objects.new("cam", cam)
    co.location = at
    co.rotation_euler = (aim - at).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(co)
    s.camera = co
    about = {k: spec[k] for k in ("id", "age", "male", "yaw", "hair", "hair_color", "beard", "glasses", "extra", "cap", "eyes")}
    about["margin"] = margin
    if real:
        about["iris covered"] = seen
        print("iris covered above and below, mm", spec["id"], seen, flush=True)
        cam.dof.use_dof = True
        near = min((Vector(place(c_[None] + np.array([[0, 0, radius]]))[0]) for _, c_, radius, _ in eyes), key=lambda p: (p - at).length)
        cam.dof.focus_distance = (near - at).length + 0.05
        cam.dof.aperture_fstop = c["stop"]
        about.update(room(s, spec, random.Random("room " + spec["id"][:-2]), yaw))
    else:
        w = bpy.data.worlds.new("w")
        w.use_nodes = True
        w.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
        w.node_tree.nodes["Background"].inputs[1].default_value = mode["world"]
        s.world = w
    side = 1 if spec["yaw"] > 0 else -1
    turn = np.array([[math.cos(yaw), -math.sin(yaw)], [math.sin(yaw), math.cos(yaw)]])
    for l in ("key", "fill", "rim"):
        if l in mode:
            x, y, z = mode[l]["at"]
            x, y = turn @ np.array([x * side, y])
            light(aim + Vector((x, y, z)), mode[l]["size"], mode[l]["power"], mode[l]["color"], aim)
    s.render.resolution_x, s.render.resolution_y = [round(k * mode["scale"] * margin) for k in size]
    s.render.filepath = path[:-4] + ".exr"
    bpy.ops.render.render(write_still=True)
    gather(path[:-4] + ".exr", about, ("beauty", "base") if real else None)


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
