import json
import math
import os
import random
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
RAW = os.path.join(os.path.dirname(os.path.dirname(HERE)), "data/raw/rooms")
LOOK = json.load(open(os.path.join(HERE, "rooms.json")))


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
    s.cycles.samples = int(os.environ.get("NI_SAMPLES", LOOK["samples"]))
    s.cycles.use_denoising = True
    s.cycles.denoiser = "OPTIX" if s.cycles.device == "GPU" else "OPENIMAGEDENOISE"
    s.cycles.max_bounces = 10
    s.cycles.sample_clamp_indirect = 8
    i = s.render.image_settings
    i.file_format = "OPEN_EXR"
    i.color_depth = "16"
    s.view_settings.view_transform = "Raw"
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    s.world = w
    return s


def sky(color, power):
    n = bpy.context.scene.world.node_tree.nodes["Background"]
    n.inputs[0].default_value = (*color, 1)
    n.inputs[1].default_value = power


def plain(name, color, rough=0.5, metal=0.0, glow=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    if glow:
        b.inputs["Emission Color"].default_value = (*color, 1)
        b.inputs["Emission Strength"].default_value = glow
    return m


def image(path, data):
    i = bpy.data.images.load(path, check_existing=True)
    if data:
        i.colorspace_settings.name = "Non-Color"
    return i


def surface(name, size, tint=(1, 1, 1), sat=1.0, rough=None, bump=1.0, metal=0.0, through=0.0):
    folder = os.path.join(RAW, name, "textures")
    files = {k: os.path.join(folder, f) for f in sorted(os.listdir(folder)) for k in ("diff", "nor_gl", "rough") if f"_{k}_" in f}
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    b = t.nodes["Principled BSDF"]
    where, scale = t.nodes.new("ShaderNodeTexCoord"), t.nodes.new("ShaderNodeMapping")
    scale.inputs["Scale"].default_value = (1 / size,) * 3
    t.links.new(where.outputs["Object"], scale.inputs[0])

    def picture(kind, data):
        n = t.nodes.new("ShaderNodeTexImage")
        n.image = image(files[kind], data)
        n.projection, n.projection_blend = "BOX", 0.15
        t.links.new(scale.outputs[0], n.inputs[0])
        return n

    h, x = t.nodes.new("ShaderNodeHueSaturation"), t.nodes.new("ShaderNodeVectorMath")
    h.inputs["Saturation"].default_value = sat
    x.operation = "MULTIPLY"
    x.inputs[1].default_value = tint
    t.links.new(picture("diff", False).outputs[0], h.inputs["Color"])
    t.links.new(h.outputs[0], x.inputs[0])
    t.links.new(x.outputs[0], b.inputs["Base Color"])
    b.inputs["Metallic"].default_value = metal
    if rough is not None:
        b.inputs["Roughness"].default_value = rough
    elif "rough" in files:
        t.links.new(picture("rough", True).outputs[0], b.inputs["Roughness"])
    if "nor_gl" in files and bump:
        n = t.nodes.new("ShaderNodeNormalMap")
        n.inputs["Strength"].default_value = bump
        t.links.new(picture("nor_gl", True).outputs[0], n.inputs["Color"])
        t.links.new(n.outputs[0], b.inputs["Normal"])
    if through:
        d, mix = t.nodes.new("ShaderNodeBsdfTranslucent"), t.nodes.new("ShaderNodeMixShader")
        t.links.new(x.outputs[0], d.inputs[0])
        mix.inputs[0].default_value = through
        t.links.new(b.outputs[0], mix.inputs[1])
        t.links.new(d.outputs[0], mix.inputs[2])
        t.links.new(mix.outputs[0], t.nodes["Material Output"].inputs[0])
    return m


def mesh(name, verts, faces, material, smooth=True):
    d = bpy.data.meshes.new(name)
    d.from_pydata([tuple(map(float, v)) for v in verts], [], [tuple(map(int, f)) for f in faces])
    d.materials.append(material)
    if smooth:
        d.shade_smooth()
    o = bpy.data.objects.new(name, d)
    bpy.context.scene.collection.objects.link(o)
    return o


def box(low, high, material, soft=0.0):
    (x, y, z), (a, b, c) = low, high
    v = [(x, y, z), (a, y, z), (a, b, z), (x, b, z), (x, y, c), (a, y, c), (a, b, c), (x, b, c)]
    o = mesh("box", v, [(0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], material, False)
    if soft:
        k = o.modifiers.new("soft", "BEVEL")
        k.width, k.segments = soft, 3
    return o


def lathe(at, profile, material, n=96, flutes=0, deep=0.0):
    r, z = np.array([p[0] for p in profile], float), np.array([p[1] for p in profile], float)
    cut = np.array([p[2] if len(p) > 2 else 0.0 for p in profile])
    a = np.arange(n) / n * 2 * np.pi
    groove = np.clip(np.abs(np.sin(a * flutes / 2)), 0, 1) ** 0.6 - 1 if flutes else np.zeros(n)
    v = [(at[0] + (r[i] + deep * cut[i] * groove[j]) * math.cos(a[j]), at[1] + (r[i] + deep * cut[i] * groove[j]) * math.sin(a[j]), at[2] + z[i]) for i in range(len(r)) for j in range(n)]
    f = [(i * n + j, i * n + (j + 1) % n, (i + 1) * n + (j + 1) % n, (i + 1) * n + j) for i in range(len(r) - 1) for j in range(n)]
    return mesh("lathe", v, f, material)


def moulding(x0, x1, z0, z1, y, wide, material):
    steps = [(0.0, 0.0), (0.15, 0.6), (0.35, 1.0), (0.5, 0.75), (0.65, 0.8), (0.85, 0.35), (1.0, 0.0)]
    v, f = [], []
    for s, up in steps:
        k = s * wide
        v += [(x0 + k, y - up * wide * 0.5, z0 + k), (x1 - k, y - up * wide * 0.5, z0 + k), (x1 - k, y - up * wide * 0.5, z1 - k), (x0 + k, y - up * wide * 0.5, z1 - k)]
    for i in range(len(steps) - 1):
        f += [(i * 4 + j, i * 4 + (j + 1) % 4, (i + 1) * 4 + (j + 1) % 4, (i + 1) * 4 + j) for j in range(4)]
    return mesh("moulding", v, f, material, False)


def cornice(x0, x1, y, z, tall, material):
    p = [(0.0, 0.0), (0.12, 0.0), (0.14, 0.12), (0.3, 0.2), (0.34, 0.42), (0.6, 0.55), (0.66, 0.8), (0.9, 0.86), (1.0, 1.0), (0.0, 1.0)]
    v = [(x, y - a * tall, z + b * tall) for x in (x0, x1) for a, b in p]
    n = len(p)
    return mesh("cornice", v, [(i, i + 1, n + i + 1, n + i) for i in range(n - 1)], material, False)


def cloth(at, along, wide, tall, material, folds=9, deep=0.05, seed=1, gather=0.0):
    r = random.Random(seed)
    wave = [(r.uniform(0.7, 1.4) * folds, r.uniform(0, 6.28), r.uniform(0.4, 1.0)) for _ in range(4)]
    nx, nz = 260, 40
    along, out = Vector(along).normalized(), Vector(along).normalized().cross(Vector((0, 0, 1)))
    v = []
    for i in range(nz + 1):
        t = i / nz
        for j in range(nx + 1):
            s = j / nx
            fold = sum(k * math.sin(s * w * 6.283 + p + t * 0.5 * k) for w, p, k in wave) / 2.2
            waist = 1 - gather * math.exp(-((t - 0.45) / 0.16) ** 2)
            v.append(Vector(at) + along * (s * wide * waist) + out * (fold * deep * (0.55 + 0.45 * t)) + Vector((0, 0, -t * tall)))
    m = nx + 1
    return mesh("cloth", v, [(i * m + j, i * m + j + 1, (i + 1) * m + j + 1, (i + 1) * m + j) for i in range(nz) for j in range(nx)], material)


def bring(name, at, turn=0.0, size=1.0, tilt=0.0, only=None):
    with bpy.data.libraries.load(os.path.join(RAW, name, name + ".blend")) as (a, b):
        b.objects = a.objects
    whole = Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Rotation(math.radians(tilt), 4, "X") @ Matrix.Scale(size, 4)
    kept = []
    for o in b.objects:
        if o.type != "MESH" or o.name.startswith("wdg") or only and only not in o.name:
            continue
        bpy.context.scene.collection.objects.link(o)
        kept.append(o)
    bpy.context.view_layer.update()
    places = {o: o.matrix_world.copy() for o in kept}
    for o in kept:
        o.parent = None
        o.matrix_world = whole @ places[o]
    return kept


def lamp(kind, at, power, color=(1, 1, 1), size=1.0, aim=None, tall=None, angle=None):
    d = bpy.data.lights.new("l", kind)
    d.energy, d.color = power, color
    if kind == "AREA":
        d.size = size
        if tall:
            d.shape, d.size_y = "RECTANGLE", tall
    elif kind == "SUN":
        d.angle = math.radians(size)
    else:
        d.shadow_soft_size = size
        if kind == "SPOT":
            d.spot_size, d.spot_blend = math.radians(angle), 0.6
    o = bpy.data.objects.new("l", d)
    o.location = at
    if aim is not None:
        o.rotation_euler = (Vector(aim) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(o)
    return o


def picture(path, size, rough=0.7, dim=1.0):
    m = bpy.data.materials.new("picture")
    m.use_nodes = True
    t = m.node_tree
    n, x = t.nodes.new("ShaderNodeTexImage"), t.nodes.new("ShaderNodeVectorMath")
    n.image = image(path, False)
    n.extension = "EXTEND"
    x.operation = "MULTIPLY"
    x.inputs[1].default_value = (dim,) * 3
    t.links.new(n.outputs[0], x.inputs[0])
    t.links.new(x.outputs[0], t.nodes["Principled BSDF"].inputs["Base Color"])
    t.nodes["Principled BSDF"].inputs["Roughness"].default_value = rough
    nx, ny = 60, 30
    w, h = size
    r = random.Random(4)
    v, uv = [], []
    for j in range(ny + 1):
        for i in range(nx + 1):
            s, u = i / nx, j / ny
            fold = 0.006 * abs(((s * 4) % 1) - 0.5) + 0.006 * abs(((u * 2) % 1) - 0.5)
            curl = 0.05 * max(0.0, s - 0.86) ** 1.5 * (1 - u) * 14
            v.append((s * w - w / 2, -fold - curl, u * h - h / 2))
            uv.append((s, u))
    f = [(j * (nx + 1) + i, j * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i) for j in range(ny) for i in range(nx)]
    o = mesh("picture", v, f, m)
    k = o.data.uv_layers.new(name="uv")
    for p in o.data.polygons:
        for l, q in zip(p.loop_indices, p.vertices):
            k.data[l].uv = uv[q]
    return o


def gilded():
    gold = plain("gold", (0.72, 0.52, 0.26), 0.28, 1.0)
    wall = surface("quatrefoil_jacquard_fabric", 0.42, (0.10, 0.22, 0.24), 0.0, 0.55, 0.8)
    dark = plain("panel", (0.035, 0.05, 0.055), 0.35)
    ivory = plain("ivory", (0.62, 0.61, 0.60), 0.45)
    back = 5.0
    box((-6, back, 0), (6, back + 0.1, 4.6), wall)
    box((-6, back - 0.03, 0), (6, back, 0.95), dark)
    box((-6, back - 0.07, 0.93), (6, back, 1.0), gold, 0.02)
    box((-6, -3, -0.1), (6, back, 0), surface("herringbone_parquet", 1.4, (0.55, 0.5, 0.5), 0.6, 0.25, 0.6))
    box((-6, -3, 4.6), (6, back, 4.7), ivory)
    cornice(-6, 6, back, 4.1, 0.5, gold)
    for x in (-4.65, -2.35, 0.0, 2.35, 4.65):
        moulding(x - 1.02, x + 1.02, 1.12, 3.95, back, 0.085, gold)
        moulding(x - 1.02, x + 1.02, 0.16, 0.82, back - 0.03, 0.05, gold)
    for x in (-3.5, -1.175, 1.175, 3.5):
        box((x - 0.11, back - 0.06, 1.0), (x + 0.11, back, 4.1), ivory, 0.015)
        moulding(x - 0.09, x + 0.09, 1.1, 4.0, back - 0.06, 0.022, gold)
    bring("fancy_picture_frame_02", (-2.35, back - 0.02, 2.35), 0, 2.2)
    bring("fancy_picture_frame_01", (2.35, back - 0.02, 2.4), 0, 2.7)
    bring("ornate_mirror_01", (0.0, back - 0.02, 2.55), 0, 2.4)
    box((-0.95, back - 0.42, 1.0), (0.95, back, 1.09), surface("marble_01", 1.0, (0.9, 0.9, 0.92), 0.2, 0.15, 0.3), 0.02)
    for x in (-0.8, 0.8):
        box((x - 0.1, back - 0.34, 0), (x + 0.1, back, 1.0), gold, 0.03)
    bring("mantel_clock_01", (0.0, back - 0.24, 1.09), 0, 1.0, only="mantel_clock")
    for x in (-0.62, 0.62):
        bring("brass_vase_01", (x, back - 0.22, 1.09), 0, 0.75)
    for x, y, k in ((-1.2, 4.0, 1.0), (1.2, 4.0, 1.0)):
        bring("Chandelier_03", (x, y, 2.95), 20, k)
        box((x - 0.006, y - 0.006, 2.9), (x + 0.006, y + 0.006, 4.6), gold)
        lamp("POINT", (x, y - 0.1, 2.45), 45, (1.0, 0.90, 0.80), 0.25)
    velvet = surface("velour_velvet", 0.6, (0.42, 0.05, 0.07), 0.0, 0.6, 0.5)
    for x, k in ((-5.55, 1), (4.35, 2)):
        cloth((x, back - 0.35, 4.1), (1, 0, 0), 1.25, 4.1, velvet, 4, 0.09, k)
    lamp("AREA", (-5.5, 1.0, 3.0), 260, (0.86, 0.93, 1.0), 2.0, (0, 5, 1.4), 3.0)
    sky((0.8, 0.88, 1.0), 0.05)


def marble():
    white = surface("marble_01", 1.6, (1.02, 1.02, 1.05), 0.15, 0.22, 0.2)
    grey = surface("marble_01", 1.1, (0.32, 0.34, 0.38), 0.2, 0.16, 0.2)
    back = 6.4
    box((-8, back, 0), (8, back + 0.1, 5.4), white)
    box((-8, back - 0.05, 0), (8, back, 0.5), grey, 0.01)
    for i in range(-10, 10):
        for j in range(-4, 9):
            box((i * 0.8, j * 0.8, -0.05), (i * 0.8 + 0.797, j * 0.8 + 0.797, 0), grey if (i + j) % 2 else white)
    cornice(-8, 8, back, 4.55, 0.55, white)
    box((-8, -3, 5.4), (8, back, 5.5), white)
    shaft = [(0.46, 0.0), (0.46, 0.14), (0.41, 0.15), (0.44, 0.21), (0.41, 0.27), (0.36, 0.29), (0.385, 0.34), (0.345, 0.38)]
    shaft += [(0.33 - 0.045 * (t ** 1.6), 0.42 + 3.6 * t, min(1.0, t * 30, (1 - t) * 30)) for t in np.linspace(0, 1, 40)]
    shaft += [(0.30, 4.05), (0.33, 4.09), (0.31, 4.13), (0.33, 4.2), (0.42, 4.3), (0.47, 4.36), (0.47, 4.55)]
    for x in (-4.4, -2.2, 0.0, 2.2, 4.4):
        lathe((x, back - 1.15, 0), shaft, white, 160, 20, 0.045)
        box((x - 0.5, back - 1.65, 0), (x + 0.5, back - 0.65, 0.08), white, 0.01)
    box((-8, back - 1.6, 4.55), (8, back - 0.7, 5.4), white)
    for x, name, k, t in ((-3.3, "marble_bust_01", 1.5, 20), (1.1, "marble_bust_01", 1.5, -15), (3.3, "marble_bust_01", 1.5, -30)):
        box((x - 0.27, back - 0.75, 0), (x + 0.27, back - 0.2, 1.25), grey, 0.015)
        box((x - 0.31, back - 0.79, 1.25), (x + 0.31, back - 0.16, 1.32), white, 0.012)
        bring(name, (x, back - 0.47, 1.32), t, k)
        lamp("SPOT", (x + 0.3, back - 1.9, 4.3), 130, (1, 0.97, 0.94), 0.1, (x, back - 0.4, 1.7), angle=34)
    lamp("AREA", (-7.0, 2.0, 3.4), 430, (0.88, 0.94, 1.0), 2.6, (1, 6, 1.5), 3.6)
    sky((0.8, 0.88, 1.0), 0.16)


def tent():
    canvas = surface("rough_linen", 0.5, (0.36, 0.38, 0.30), 0.35, 0.95, 1.0, 0.0, 0.25)
    wood = surface("plywood", 1.6, (0.42, 0.38, 0.34), 0.6, 0.7, 0.4)
    rope = plain("rope", (0.35, 0.32, 0.27), 0.9)
    iron = plain("iron", (0.12, 0.13, 0.13), 0.45, 0.8)
    back, half, eave, top = 3.7, 3.3, 1.75, 3.1
    r = random.Random(3)
    waves = [(r.uniform(0.6, 3.2), r.uniform(0.6, 3.2), r.uniform(0, 6.28), r.uniform(0.3, 1.0)) for _ in range(14)]
    ripple = lambda a, b: sum(k * math.sin(a * p + b * q + s) for p, q, s, k in waves) / 5

    def sheet(place, na, nb):
        v = [place(i / na, j / nb) for j in range(nb + 1) for i in range(na + 1)]
        m = na + 1
        return mesh("canvas", v, [(j * m + i, j * m + i + 1, (j + 1) * m + i + 1, (j + 1) * m + i) for j in range(nb) for i in range(na)], canvas)

    def end(s, t):
        x = (s * 2 - 1) * half
        high = eave + (top - eave) * (1 - abs(x) / half)
        z = t * high
        return (x, back + 0.05 * ripple(x * 1.6, z * 0.7) + 0.05 * math.sin(math.pi * t) + 0.012 * math.sin(x * 21 + z * 3 + 2 * ripple(x, z)), z)

    sheet(end, 220, 90)
    for side in (-1, 1):
        def roof(s, t, side=side):
            y = -2.0 + s * (back + 2.0)
            sag = 0.11 * math.sin(math.pi * t) * (0.55 + 0.45 * abs(math.sin(math.pi * y / 1.85)))
            return (side * half * (1 - t), y, eave + (top - eave) * t - sag + 0.02 * ripple(y * 2, t * 4))

        def flank(s, t, side=side):
            y = -2.0 + s * (back + 2.0)
            return (side * (half + 0.05 * ripple(y * 2, t * 3) + 0.03 * math.sin(y * 9)), y, t * eave)

        sheet(roof, 200, 60)
        sheet(flank, 160, 40)
        box((side * half - 0.03, back - 0.12, 0), (side * half + 0.03, back - 0.06, eave), wood)
    box((-0.065, back - 0.2, 0), (0.025, back - 0.13, top), wood, 0.01)
    box((-0.04, -2, top - 0.08), (0.04, back, top), wood, 0.01)
    box((-6, -3, -0.05), (6, back + 1, 0), surface("dirty_concrete", 2.0, (0.42, 0.38, 0.33), 0.5, 1.0, 1.0))
    chart = picture(os.path.join(RAW, "map.png"), (2.0, 1.03), 0.75, 0.8)
    chart.location = (1.32, back - 0.26, 1.42)
    chart.rotation_euler = (math.radians(-2), 0, 0)
    box((0.28, back - 0.2, 0.86), (2.36, back - 0.17, 1.98), wood, 0.005)
    for x in (0.40, 2.24):
        box((x - 0.03, back - 0.22, 0), (x + 0.03, back - 0.17, 2.04), wood, 0.004)
    box((-2.75, back - 1.0, 0.72), (-0.45, back - 0.3, 0.76), wood, 0.005)
    for x in (-2.6, -0.6):
        for y in (back - 0.95, back - 0.35):
            box((x - 0.025, y - 0.025, 0), (x + 0.025, y + 0.025, 0.72), wood)
    bring("vintage_radio_transceiver", (-1.75, back - 0.6, 0.76), 12, 1.35)
    bring("ammo_box", (-0.8, back - 0.6, 0.76), 70, 1.3)
    bring("Lantern_01", (-2.5, back - 0.7, 0.76), 30, 1.2)
    bring("wooden_military_crate", (2.2, back - 0.7, 0), -8, 1.1)
    bring("old_military_crate", (0.9, back - 0.75, 0), 4, 0.8)
    bring("metal_jerrycan_green", (-0.15, back - 0.5, 0), 25, 1.1)
    bring("folding_wooden_stool", (-1.2, back - 1.4, 0), 30, 1.0)
    for x, y in ((0.3, 2.5), (-1.55, 2.7)):
        box((x - 0.004, y - 0.004, 2.12), (x + 0.004, y + 0.004, 3.0), rope)
        lathe((x, y, 1.98), [(0.02, 0.15), (0.03, 0.12), (0.17, 0.02), (0.18, 0.0)], iron, 48)
        lathe((x, y, 1.94), [(0.001, 0.0), (0.025, 0.012), (0.034, 0.04), (0.025, 0.07), (0.015, 0.09)], plain("bulb", (1.0, 0.90, 0.78), 0.3, 0, 30), 24)
        lamp("POINT", (x, y, 1.9), 42, (1.0, 0.88, 0.76), 0.06)
    lamp("AREA", (-2.6, 0.2, 1.8), 30, (0.85, 0.93, 1.0), 1.6, (0, 3.4, 1.2))
    lamp("SUN", (0, 0, 9), 2.4, (0.9, 0.95, 1.0), 20, (1.5, 3, 0))
    sky((0.75, 0.86, 1.0), 0.25)


def cell():
    wall = surface("white_plaster_02", 1.9, (0.80, 0.82, 0.85), 0.2, 0.95, 1.4)
    floor = surface("concrete_floor_worn_001", 2.4, (0.55, 0.56, 0.58), 0.3, 0.7, 1.0)
    iron = plain("iron", (0.07, 0.075, 0.08), 0.5, 0.7)
    back, half, tall = 3.6, 2.45, 3.3
    x0, x1, z0, z1 = 0.62, 1.42, 1.36, 1.94
    for low, high in (((-half, 1.25), (half, z0)), ((-half, z0), (x0, z1)), ((x1, z0), (half, z1)), ((-half, z1), (half, tall))):
        box((low[0], back, low[1]), (high[0], back + 0.45, high[1]), wall)
    box((-half, back, 0), (half, back + 0.45, 1.25), wall)
    box((-half - 0.3, -3, 0), (-half, back, tall), wall)
    box((half, -3, 0), (half + 0.3, back, tall), wall)
    box((-half, -3, -0.1), (half, back, 0), floor)
    box((-half, -3, tall), (half, back, tall + 0.1), wall)
    wood = surface("plywood", 1.2, (0.20, 0.17, 0.15), 0.5, 0.8, 0.5)
    for low, high in (((x0, z0), (x0 + 0.05, z1)), ((x1 - 0.05, z0), (x1, z1)), ((x0, z0), (x1, z0 + 0.05)), ((x0, z1 - 0.05), (x1, z1)), (((x0 + x1) / 2 - 0.02, z0), ((x0 + x1) / 2 + 0.02, z1)), ((x0, 1.70), (x1, 1.735))):
        box((low[0], back + 0.2, low[1]), (high[0], back + 0.25, high[1]), wood)
    box((-0.55, back - 0.24, 1.42), (0.2, back, 1.455), wood, 0.004)
    for x, wide, high, tint in ((-0.45, 0.05, 0.24, (0.10, 0.03, 0.03)), (-0.395, 0.035, 0.21, (0.04, 0.06, 0.09)), (-0.355, 0.06, 0.26, (0.05, 0.05, 0.05)), (-0.29, 0.04, 0.22, (0.12, 0.11, 0.10))):
        box((x, back - 0.19, 1.455), (x + wide, back - 0.03, 1.455 + high), plain("book", tint, 0.7), 0.004)
    bring("old_bed_frame", (-1.72, back - 1.15, 0), 0, 0.98)
    box((-2.1, back - 2.05, 0.44), (-1.35, back - 0.2, 0.56), surface("rough_linen", 0.5, (0.45, 0.47, 0.5), 0.1, 0.95, 1.0), 0.05)
    bring("wooden_stool_01", (0.98, back - 0.5, 0), 20, 1.3)
    glass = plain("day", (0.80, 0.90, 1.0), 1, 0, 3.0)
    box((x0 - 0.6, back + 0.9, z0 - 0.7), (x1 + 0.6, back + 0.92, z1 + 1.2), glass)
    lamp("SPOT", (1.9, -1.4, 3.1), 700, (0.93, 0.96, 1.0), 0.03, (0.1, back, 1.5), angle=64)
    lamp("AREA", (-1.0, -1.5, 3.2), 130, (0.9, 0.95, 1.0), 1.6, (0, 3.5, 1.2))
    box((1.08, -0.35, 1.5), (1.12, -0.33, 3.2), iron)
    box((0.6, -0.35, 2.4), (1.7, -0.33, 2.44), iron)
    sky((0.8, 0.88, 1.0), 0.04)


def main(names, out):
    c = LOOK["camera"]
    os.makedirs(out, exist_ok=True)
    for name in names:
        s = clear()
        globals()[name]()
        cam = bpy.data.cameras.new("cam")
        cam.sensor_fit, cam.angle = "HORIZONTAL", math.radians(LOOK["rooms"][name]["angle"])
        w, h = c["size"]
        cam.shift_y = -(0.5 - LOOK["rooms"][name]["horizon"]) * h / w
        cam.dof.use_dof = True
        cam.dof.focus_distance, cam.dof.aperture_fstop = c["focus"], c["stop"]
        o = bpy.data.objects.new("cam", cam)
        o.location, o.rotation_euler = (0, 0, c["height"]), (math.pi / 2, 0, 0)
        s.collection.objects.link(o)
        s.camera = o
        s.render.resolution_x, s.render.resolution_y = w, h
        s.render.filepath = os.path.join(out, name + ".exr")
        bpy.ops.render.render(write_still=True)
        shot = bpy.data.images.load(os.path.abspath(s.render.filepath))
        px = np.empty(w * h * 4, np.float32)
        shot.pixels.foreach_get(px)
        np.save(os.path.join(out, name + ".npy"), px.reshape(h, w, 4)[::-1, :, :3].astype(np.float16))
        os.remove(s.render.filepath)


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    main(a[1].split(",") if len(a) > 1 else list(LOOK["rooms"]), a[0])
