import functools
import json
import math
import os
import random
import sys
import time

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import human

HAIR = {"black": (0.012, 0.010, 0.009), "dark": (0.035, 0.020, 0.013), "brown": (0.085, 0.042, 0.021), "light": (0.22, 0.125, 0.06),
        "blond": (0.45, 0.30, 0.15), "red": (0.24, 0.065, 0.022), "grey": (0.33, 0.32, 0.31), "white": (0.72, 0.71, 0.69)}


def node_material(name, look, tint=None, rough=0.6, sss=0.0, alpha=False, gain=1.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    b.inputs["Roughness"].default_value = rough
    b.inputs["Specular IOR Level"].default_value = 0.35
    if look["texture"]:
        i = t.nodes.new("ShaderNodeTexImage")
        i.image = bpy.data.images.load(look["texture"], check_existing=True)
        out = i.outputs["Color"]
        if tint is not None:
            g = t.nodes.new("ShaderNodeRGBToBW")
            t.links.new(out, g.inputs[0])
            r = t.nodes.new("ShaderNodeMapRange")
            r.inputs["From Min"].default_value = 0.0
            r.inputs["From Max"].default_value = 0.55
            r.inputs["To Min"].default_value = 0.35
            r.inputs["To Max"].default_value = 1.9
            t.links.new(g.outputs[0], r.inputs["Value"])
            c = t.nodes.new("ShaderNodeVectorMath")
            c.operation = "SCALE"
            c.inputs[0].default_value = tint
            t.links.new(r.outputs[0], c.inputs["Scale"])
            out = c.outputs[0]
        elif gain != 1.0:
            c = t.nodes.new("ShaderNodeVectorMath")
            c.operation = "SCALE"
            t.links.new(out, c.inputs[0])
            c.inputs["Scale"].default_value = gain
            out = c.outputs[0]
        t.links.new(out, b.inputs["Base Color"])
        if alpha:
            g = t.nodes.new("ShaderNodeMath")
            g.operation = "GREATER_THAN"
            g.inputs[1].default_value = 0.9 if rough == 0.3 else 0.45
            t.links.new(i.outputs["Alpha"], g.inputs[0])
            t.links.new(g.outputs[0], b.inputs["Alpha"])
    else:
        b.inputs["Base Color"].default_value = (*(tint or look["color"]), 1)
    if look.get("second"):
        i = t.nodes.new("ShaderNodeTexImage")
        i.image = bpy.data.images.load(look["second"], check_existing=True)
        x = t.nodes.new("ShaderNodeMix")
        x.data_type = "RGBA"
        x.inputs[0].default_value = look["mix"]
        t.links.new(out, x.inputs[6])
        t.links.new(i.outputs["Color"], x.inputs[7])
        t.links.new(x.outputs[2], b.inputs["Base Color"])
    if sss:
        b.inputs["Subsurface Weight"].default_value = sss
        b.inputs["Subsurface Radius"].default_value = (0.10, 0.035, 0.02)
        b.inputs["Subsurface Scale"].default_value = 1.0
    return m


def recolor(m, hue=0.5, sat=1.0, val=1.0):
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    h = t.nodes.new("ShaderNodeHueSaturation")
    h.inputs["Hue"].default_value, h.inputs["Saturation"].default_value, h.inputs["Value"].default_value = hue, sat, val
    links = b.inputs["Base Color"].links
    if links:
        src = links[0].from_socket
        t.links.new(src, h.inputs["Color"])
    else:
        h.inputs["Color"].default_value = b.inputs["Base Color"].default_value
    t.links.new(h.outputs[0], b.inputs["Base Color"])


def plain(name, color, rough=0.8, metal=0.0):
    m = bpy.data.materials.new(name)
    m.pass_index = KINDS["hat"]
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal * 0.0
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


def peaked_cap(v, color, band):
    c, r = skull(v)
    at = (0, c[1] - 0.50, c[2])
    cloth, dark, gold = plain("cap", color, 0.9), plain("band", band, 0.7), plain("gold", (0.62, 0.42, 0.12), 0.3, 0.9)
    lathe(at, (r[0] * 1.09, r[1] * 1.06), [(0.98, 0.0), (1.0, 0.02), (1.0, 0.26), (0.99, 0.28)], dark, -0.10)
    up = lambda a, k: 0.10 * math.cos(a) * (k > 0)
    lathe(at, (r[0] * 1.09, r[1] * 1.06), [(1.0, 0.27), (1.22, 0.46), (1.26, 0.52), (1.18, 0.58), (0.7, 0.62), (0.0, 0.63)], cloth, -0.10, lift=up)
    lathe(at, (r[0] * 1.10, r[1] * 1.07), [(1.0, 0.23), (1.02, 0.25), (1.0, 0.27)], gold, -0.10)
    n, pv, pf = 24, [], []
    for i in range(n + 1):
        a = -1.05 + 2.1 * i / n
        for k in range(5):
            q = k / 4
            out = 1.07 + q * 0.40 * math.cos(a * 1.42)
            pv.append((math.sin(a) * r[0] * out, at[1] + 0.03 - q * 0.13 + 0.05 * (1 - math.cos(a)), at[2] + math.cos(a) * r[1] * out + 0.02))
    for i in range(n):
        for k in range(4):
            pf.append([i * 5 + k, i * 5 + k + 1, i * 5 + k + 6, i * 5 + k + 5])
    build("peak", np.array(pv), pf, np.zeros((1, 2)), [[0] * 4 for _ in pf], plain("peak", (0.01, 0.01, 0.012), 0.45), smooth=1)
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.095, location=(0, -(at[2] + r[1] * 1.14), at[1] + 0.32))
    b = bpy.context.object
    b.scale = (1, 0.35, 1.15)
    b.data.materials.append(gold)


def dome(v, color, height, low=0.52, wide=1.07, rough=0.9):
    c, r = skull(v)
    at = (0, c[1] - low, c[2])
    lathe(at, (r[0] * wide, r[1] * (wide - 0.02)), [(0.99, 0.0), (1.01, 0.03), (1.01, height * 0.6), (0.95, height * 0.85), (0.72, height), (0.0, height + 0.05)], plain("dome", color, rough), -0.16)


def turban(v, color):
    c, r = skull(v)
    m = plain("turban", color, 0.95)
    for i in range(6):
        h = -0.64 + i * 0.12
        w = 1.10 + 0.13 * math.sin(math.pi * (i + 1) / 7)
        k = i
        lathe((0, c[1] + h, c[2]), (r[0] * w, r[1] * w), [(0.90, -0.02), (1.06, 0.0), (1.09, 0.07), (1.05, 0.15), (0.86, 0.16)], m, -0.16, lift=lambda a, _k: 0.05 * math.sin(a * 2 + k * 1.3))
    dome(v, color, 0.42, 0.38, 1.0)


def scarf(v, color, man=False):
    h = v[:13380]
    top = h[:, 1].max()
    front = h[(h[:, 1] > top - 2.5) & (h[:, 1] < top - 2.0), 2].max()
    c, r = skull(v)
    z = c[2] + 0.02
    wide = np.abs(h[(h[:, 1] > top - 2.3) & (h[:, 1] < top - 0.5), 0]).max()
    x0, z0 = max(r[0] * 1.21, wide * (1.06 if man else 1.0)), r[1] * 1.10
    low = 0.0 if man else 1.0
    rows = [(0.0, 0.10, 1, 1), (0.35, 0.09, 1, 1), (0.66, -0.02, 1, 1), (0.88, -0.22, 1, 1), (0.99, -0.48, 1, 1), (1.03, -0.80, 1, 1), (1.04, -1.15, 1, 1), (1.02, -1.50, 1, 1), (0.99, -1.85, 1, 1)]
    if man:
        rows += [(1.04, -2.2, 1, 0.98), (1.14, -2.6, 1.05, 0.98), (1.32, -3.0, 1.15, 1.0), (1.55, -3.4, 1.3, 1.05), (1.75, -3.9, 1.4, 1.1)]
    else:
        rows += [(0.95, -2.12, 1, 1), (0.90, -2.36, 1, 0.98), (0.95, -2.60, 1.06, 1.0), (1.18, -2.86, 1.25, 1.06), (1.50, -3.20, 1.45, 1.1), (1.75, -3.8, 1.6, 1.2)]
    fine = []
    for (a, b) in zip(rows, rows[1:]):
        for i in range(4):
            t = i / 4
            fine.append(tuple(p + (q - p) * t for p, q in zip(a, b)))
    fine.append(rows[-1])
    n = 160
    vs, fs = [], []
    for k, (w, y, sx, sz) in enumerate(fine):
        for i in range(n):
            a = math.tau * i / n
            fold = 0.022 * math.sin(a * 9 + y * 2.2) * min(1, max(0, -y - 0.7)) + 0.012 * math.sin(a * 23 - y * 5) * min(1, max(0, -y - 0.4))
            q = w * (1 + fold)
            vs.append((math.sin(a) * x0 * q * sx, top + y, z + math.cos(a) * z0 * q * sz))
    cy = top - 1.18

    def inside(p):
        ang, y = math.atan2(p[0], p[2] - z), p[1]
        if p[2] <= z:
            return 9.0
        if man and y < cy:
            return abs(ang) / (1.0 - 0.06 * min(cy - y, 2.5))
        return math.sqrt((ang / (1.0 if man else 1.12)) ** 2 + ((y - cy) / ((0.62 if man else 0.72) if y > cy else 1.02)) ** 2)

    gap = [inside(p) for p in vs]
    for k in range(len(fine) - 1):
        for i in range(n):
            j = (i + 1) % n
            quad = [k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i]
            if sum(gap[q] < 1.0 for q in quad) < 3:
                fs.append(quad)
    for q in {q for f in fs for q in f if gap[q] < 1.0}:
        x, y, w = vs[q]
        ang, rad = math.atan2(x, w - z), math.hypot(x, w - z)
        g = 1.0 / max(gap[q], 0.2)
        if not (man and y < cy):
            y = cy + (y - cy) * g
        vs[q] = (math.sin(ang * g) * rad, y, z + math.cos(ang * g) * rad)
    o, _ = build("scarf", np.array(vs), fs, np.zeros((1, 2)), [[0] * 4 for _ in fs], plain("scarf", color, 0.93), smooth=1)
    e = o.modifiers.new("even", "SMOOTH")
    e.factor, e.iterations = 0.5, 6
    o.modifiers.move(1, 0)
    k = o.modifiers.new("thick", "SOLIDIFY")
    k.thickness = 0.07
    k.offset = 1.0
    if man:
        for d in (0.0, 0.10):
            lathe((0, c[1] - 0.40 + d, z), (x0, z0), [(0.96, 0.0), (1.04, 0.0), (1.07, 0.04), (1.04, 0.08), (0.96, 0.08), (0.96, 0.0)], plain("agal", (0.01, 0.01, 0.01), 0.7), -0.10)


def collar(v):
    n = v[:13380]
    ring = n[(n[:, 1] > n[:, 1].max() - 2.55) & (n[:, 1] < n[:, 1].max() - 2.40) & (np.abs(n[:, 0]) < 0.8)]
    lo, hi = ring.min(0), ring.max(0)
    lathe((0, lo[1] - 0.02, (lo[2] + hi[2]) / 2), ((hi[0] - lo[0]) / 2 * 1.05, (hi[2] - lo[2]) / 2 * 1.08), [(1.0, -0.05), (1.02, 0.0), (0.99, 0.24), (0.97, 0.25)], plain("collar", (0.8, 0.8, 0.77), 0.6), 0.22)


def build(name, verts, faces, vt, uvs, material, keep=None, smooth=2):
    if keep is not None:
        pairs = [(f, u) for f, u in zip(faces, uvs) if all(keep[i] for i in f)]
        faces, uvs = [p[0] for p in pairs], [p[1] for p in pairs]
    used = np.unique([i for f in faces for i in f])
    remap = np.full(len(verts), -1)
    remap[used] = np.arange(len(used))
    v = verts[used]
    me = bpy.data.meshes.new(name)
    me.from_pydata([(a, -c, b) for a, b, c in v], [], [[int(remap[i]) for i in f] for f in faces])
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


def fitted(kind, name, v, tint=None, rough=0.7, alpha=None, smooth=1, gain=1.0):
    d = os.path.join(human.PACKS, kind, name)
    files = [x for x in sorted(os.listdir(d)) if x.endswith(".mhclo")]
    f = fit_of(os.path.join(d, files[0]))
    ov, vt, faces, uvs, _ = f.mesh()
    look = f.look()
    m = node_material(name, look, tint, rough, 0.0, look["alpha"] if alpha is None else alpha, gain)
    o, _ = build(name, f.place(v)[: len(ov)], faces, vt, uvs, m, smooth=smooth)
    return o, f


def fibre(o, used, weights, count, length, color, clump=0.0, drop=(0, 0, 0), thick=0.0016, rough=0.02, seed=1, normal=0.02):
    g = o.vertex_groups.new(name=f"w{len(o.vertex_groups)}")
    for i, n in enumerate(used):
        w = float(weights[n])
        if w > 0.01:
            g.add([i], w, "REPLACE")
    p = o.modifiers.new("fibre", "PARTICLE_SYSTEM").particle_system
    p.seed = seed
    p.vertex_group_density = g.name
    p.vertex_group_length = g.name
    s = p.settings
    s.type = "HAIR"
    s.count = count
    s.hair_length = length
    s.hair_step = 5
    s.render_step = 4
    s.normal_factor = normal * 0.27
    s.object_align_factor = tuple(x * 0.27 for x in drop)
    s.factor_random = 0.004
    s.child_type = "INTERPOLATED"
    s.rendered_child_count = 14
    s.clump_factor = clump
    s.roughness_1 = rough
    s.roughness_endpoint = rough
    s.root_radius = 1.0
    s.tip_radius = 0.35
    s.radius_scale = thick
    m = bpy.data.materials.new("fibre")
    m.pass_index = KINDS["hair"]
    m.use_nodes = True
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = 0.45
    b.inputs["Specular IOR Level"].default_value = 0.4
    o.data.materials.append(m)
    s.material = len(o.data.materials)


def soft(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def scalp(style, rng):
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


def whiskers(style):
    b = human.base()[0]
    x, y, z = np.abs(b[:, 0]), b[:, 1], b[:, 2]
    f = soft(z, 0.05, 0.25)
    jaw = f * soft(-(y - 0.55 * soft(x, 0.34, 0.74)), -6.74, -6.60) * soft(y, 6.02, 6.16)
    lips = np.exp(-(((x) / 0.27) ** 4 + ((y - 6.60) / 0.115) ** 4))
    lip = np.exp(-(((x) / 0.30) ** 6 + ((y - 6.755) / 0.040) ** 4)) * soft(z, 0.9, 1.1)
    if style == "moustache":
        w = lip
    elif style == "goatee":
        w = np.maximum(lip, jaw * soft(-x, -0.30, -0.20) * soft(z, 0.95, 1.15))
    else:
        w = np.maximum(jaw * (1 - lips) * (1 - 0.35 * soft(x, 0.42, 0.62)), lip)
    w[13380:] = 0
    return w


KINDS = {"skin": 1, "hair": 2, "cloth": 3, "brow": 4, "lash": 5, "eye": 6, "glass": 7, "hat": 8}


def passes(s):
    l = s.view_layers[0]
    l.use_pass_diffuse_color = l.use_pass_diffuse_direct = l.use_pass_diffuse_indirect = True
    l.use_pass_normal = l.use_pass_z = l.use_pass_material_index = True
    s.use_nodes = True
    t = s.node_tree
    t.nodes.clear()
    a = t.nodes.new("CompositorNodeRLayers")
    o = t.nodes.new("CompositorNodeOutputFile")
    o.name = "files"
    o.format.file_format = "OPEN_EXR"
    o.format.color_depth = "16"
    o.file_slots.clear()
    for k, name in (("color", "DiffCol"), ("direct", "DiffDir"), ("bounce", "DiffInd"), ("normal", "Normal"), ("depth", "Depth"), ("kind", "IndexMA"), ("alpha", "Alpha")):
        o.file_slots.new(k)
        t.links.new(a.outputs[name], o.inputs[k])


def gather(folder):
    out = {}
    for f in sorted(os.listdir(folder)):
        if not f.endswith(".exr"):
            continue
        im = bpy.data.images.load(os.path.join(folder, f))
        im.colorspace_settings.name = "Non-Color"
        w, h = im.size
        a = np.empty(w * h * im.channels, np.float32)
        im.pixels.foreach_get(a)
        a = a.reshape(h, w, im.channels)[::-1]
        name = f[:-4].rstrip("0123456789")
        out[name] = (a[..., 0] if name in ("alpha", "depth", "kind") else a[..., 2::-1] if name != "normal" else a[..., :3]).clip(-1000, 1000).astype(np.float16)
        os.remove(os.path.join(folder, f))
    np.savez(folder + ".npz", **out)
    os.rmdir(folder)


def kind(o, name):
    for m in o.data.materials:
        m.pass_index = KINDS[name]
    return o


def clear():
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
    s.cycles.samples = int(os.environ.get("NI_SAMPLES", 48))
    s.cycles.use_denoising = False
    s.cycles.max_bounces = 5
    s.cycles.transparent_max_bounces = 24
    s.view_settings.view_transform = "Standard"
    s.render.film_transparent = True
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA"
    passes(s)
    s.cycles_curves.shape = "RIBBONS"
    return s


def light(where, size, power, color, aim):
    d = bpy.data.lights.new("l", "AREA")
    d.size, d.energy, d.color = size, power, color
    o = bpy.data.objects.new("l", d)
    o.location = where
    o.rotation_euler = (Vector(aim) - Vector(where)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(o)


def portrait(spec, path, size=(384, 480)):
    s = clear()
    v = human.caricature(spec, spec.get("power", 1.6))
    _, vt, faces, uvs, groups = human.base()

    def skin(name):
        d = os.path.join(human.PACKS, "skins", name)
        every = [x for x in sorted(os.listdir(d)) if x.lower().endswith((".png", ".jpg"))]
        return os.path.join(d, ([x for x in every if "diffuse" in x.lower()] or every)[0])

    look = {"texture": skin(spec["skin"]), "color": (1, 1, 1)}
    if spec.get("skin2"):
        look["second"], look["mix"] = skin(spec["skin2"]), spec["skin_mix"]
    m = node_material("skin", look, None, 0.6, 0.0, False, spec.get("gain", 1.0))
    keep = np.zeros(len(v), bool)
    keep[:13380] = True
    parts = []
    for c in spec["clothes"]:
        o, f = fitted("clothes", c, v, spec.get("cloth"), 0.85)
        if spec.get("dye"):
            recolor(o.data.materials[0], *spec["dye"])
        for i in f.delete:
            keep[i] = False
        parts.append(kind(o, "cloth"))
    body = [(f, u) for f, u, g in zip(faces, uvs, groups) if g == "body"]
    m.pass_index = KINDS["skin"]
    o, used = build("body", v, [b[0] for b in body], vt, [b[1] for b in body], m, keep)
    color = HAIR[spec["hair_color"]]
    if spec["hair"] in ("short", "receding", "ring", "crown", "buzz"):
        style = "short" if spec["hair"] == "buzz" else spec["hair"]
        n = 0.05 if spec["hair"] == "buzz" else spec.get("length", 0.16)
        fibre(o, used, scalp(style, random), 5200, 1.0, color, 0.08, (0.0, n * 0.55, -n * 0.10), 0.0034, 0.012, spec["seed"], n * 0.6)
    elif spec["hair"]:
        h, _ = fitted("hair", spec["hair"], v, tuple(c * 1.0 for c in color), 0.5, True, 1)
        kind(h, "hair")
    if spec["beard"]:
        n = {"stubble": 0.018, "moustache": 0.10, "goatee": 0.12, "short": 0.09, "full": 0.22}[spec["beard"]]
        fibre(o, used, whiskers(spec["beard"]), 5200, 1.0, tuple(c * 0.9 for c in color), 0.1, (0, -n * 0.25, -n * 0.8), 0.0026, 0.014, spec["seed"] + 1, n * 0.35)
    kind(fitted("eyebrows", spec["brows"], v, tuple(c * 0.55 for c in color), 0.8, True, 0)[0], "brow")
    kind(fitted("eyelashes", spec["lashes"], v, None, 0.8, True, 0)[0], "lash")
    e, _ = fitted("eyes", "high-poly", v, None, 0.08, True, 1)
    kind(e, "eye")
    iris = bpy.data.images.load(os.path.join(human.RAW, "eyes", spec["eyes"] + ".png"))
    for n in e.data.materials[0].node_tree.nodes:
        if n.type == "TEX_IMAGE":
            n.image = iris
    if spec["glasses"]:
        kind(fitted("clothes", spec["glasses"], v, None, 0.3, True, 0)[0], "glass")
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
        scarf(v, spec["cap"], extra == "ghutra")
    a, b = v[human.base()[2][0][0]], None
    head = v[:13380][v[:13380][:, 1] > v[:13380][:, 1].max() - 2.3]
    top, mid = head[:, 1].max(), Vector((0, -0.25, 0))
    aim = Vector((0.0, -0.30, top - 1.40 - (0.0 if spec["male"] > 0.5 else 0.05)))
    turn = math.radians(spec["yaw"])
    dist = 13.5
    cam = bpy.data.cameras.new("cam")
    cam.lens = 100
    cam.sensor_width = 36
    cam.sensor_fit = "VERTICAL"
    cam.sensor_height = 28.0
    co = bpy.data.objects.new("cam", cam)
    co.location = aim + Vector((math.sin(turn) * dist, -math.cos(turn) * dist, 0.35))
    co.rotation_euler = (aim - co.location).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(co)
    s.camera = co
    side = -1 if spec["yaw"] > 0 else 1
    light(aim + Vector((side * -5.0, -6.0, 5.5)), 3.0, 1050, (1.0, 0.93, 0.84), aim)
    light(aim + Vector((side * 6.0, -5.0, 0.5)), 6.0, 190, (0.72, 0.82, 1.0), aim)
    light(aim + Vector((side * 4.5, 5.0, 4.0)), 2.5, 700, (0.95, 0.97, 1.0), aim)
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.30, 0.33, 0.36, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.35
    s.world = w
    s.render.resolution_x, s.render.resolution_y = size
    s.render.filepath = path
    f = s.node_tree.nodes["files"]
    f.base_path = path[:-4]
    bpy.ops.render.render(write_still=True)
    gather(path[:-4])


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    specs = json.load(open(a[0]))
    os.makedirs(a[1], exist_ok=True)
    for s in specs:
        p = os.path.join(a[1], s["id"] + ".png")
        if not os.path.exists(p[:-4] + ".npz"):
            t0 = time.time()
            portrait(s, p, tuple([k * 2 for k in s.get("size", (320, 400))]))
            print("gotowe", s["id"], round(time.time() - t0, 1), flush=True)
