import functools
import math
import os
import random
import re

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RAW = os.path.join(ROOT, "data/raw/human")
MH = os.path.join(RAW, "mh/makehuman/data")
PACKS = os.path.join(RAW, "packs")


@functools.lru_cache(80)
def read_obj(path):
    v, vt, faces, uvs, groups = [], [], [], [], []
    group = ""
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            p = line.split()
            if not p:
                continue
            if p[0] == "v":
                v.append([float(x) for x in p[1:4]])
            elif p[0] == "vt":
                vt.append([float(x) for x in p[1:3]])
            elif p[0] == "g":
                group = p[1] if len(p) > 1 else ""
            elif p[0] == "f":
                c = [x.split("/") for x in p[1:]]
                faces.append([int(x[0]) - 1 for x in c])
                uvs.append([int(x[1]) - 1 if len(x) > 1 and x[1] else 0 for x in c])
                groups.append(group)
    return np.array(v), np.array(vt if vt else [[0.0, 0.0]]), faces, uvs, groups


@functools.lru_cache(None)
def base():
    return read_obj(os.path.join(MH, "3dobjs/base.obj"))


@functools.lru_cache(None)
def target(name):
    idx, off = [], []
    with open(os.path.join(MH, "targets", name + ".target"), encoding="utf-8") as f:
        for line in f:
            if line[0] in "#\n":
                continue
            p = line.split()
            idx.append(int(p[0]))
            off.append([float(x) for x in p[1:4]])
    return np.array(idx, dtype=np.int64), np.array(off).reshape(-1, 3)


def shape(spec):
    v = base()[0].copy()

    def add(name, w):
        if abs(w) > 1e-4:
            i, o = target(name)
            v[i] += o * w

    old = min(max((spec["age"] - 25.0) / 65.0, 0.0), 1.0)
    ages = {"young": 1.0 - old, "old": old}
    male = spec["male"]
    genders = {"male": male, "female": 1.0 - male}
    fat, muscle = spec["fat"], spec["muscle"]
    fats = {"maxweight": max(fat, 0), "minweight": max(-fat, 0), "averageweight": 1 - abs(fat)}
    muscles = {"maxmuscle": max(muscle, 0), "minmuscle": max(-muscle, 0), "averagemuscle": 1 - abs(muscle)}
    for g, gw in genders.items():
        for a, aw in ages.items():
            for r, rw in spec["race"].items():
                add(f"macrodetails/{r}-{g}-{a}", gw * aw * rw)
            for m, mw in muscles.items():
                for f, fw in fats.items():
                    add(f"macrodetails/universal-{g}-{a}-{m}-{f}", gw * aw * mw * fw)
    for name, w in spec["features"].items():
        add(name, w)
    return v


class Fit:
    def __init__(self, path):
        self.dir = os.path.dirname(path)
        self.scale = {}
        self.delete = set()
        self.obj = None
        self.material = None
        rows, mode = [], None
        with open(path, encoding="utf-8", errors="replace") as f:
            for line in f:
                p = line.split()
                if not p or p[0].startswith("#"):
                    continue
                if p[0] == "obj_file":
                    self.obj = os.path.join(self.dir, " ".join(p[1:]))
                elif p[0] == "material":
                    self.material = os.path.join(self.dir, " ".join(p[1:]))
                elif p[0] in ("x_scale", "y_scale", "z_scale"):
                    self.scale["xyz".index(p[0][0])] = (int(p[1]), int(p[2]), float(p[3]))
                elif p[0] == "verts":
                    mode = "v"
                elif p[0] == "delete_verts":
                    mode = "d"
                elif re.match(r"^-?\d", p[0]):
                    if mode == "v":
                        rows.append(p)
                    elif mode == "d":
                        self._drop(p)
                else:
                    mode = None
        n = len(rows)
        self.ref = np.zeros((n, 3), dtype=np.int64)
        self.w = np.zeros((n, 3))
        self.off = np.zeros((n, 3))
        for i, p in enumerate(rows):
            if len(p) < 6:
                self.ref[i] = int(p[0])
                self.w[i, 0] = 1.0
            else:
                self.ref[i] = [int(x) for x in p[:3]]
                self.w[i] = [float(x) for x in p[3:6]]
                if len(p) >= 9:
                    self.off[i] = [float(x) for x in p[6:9]]

    def _drop(self, p):
        i = 0
        while i < len(p):
            a = int(p[i])
            if i + 2 < len(p) and p[i + 1] == "-":
                self.delete.update(range(a, int(p[i + 2]) + 1))
                i += 3
            else:
                self.delete.add(a)
                i += 1

    def place(self, v):
        s = np.ones(3)
        for k, (a, b, d) in self.scale.items():
            s[k] = abs(v[a, k] - v[b, k]) / d
        return (v[self.ref] * self.w[..., None]).sum(1) + self.off * s

    def mesh(self):
        return read_obj(self.obj)

    def look(self):
        out = {"color": (0.5, 0.5, 0.5), "texture": None, "alpha": False}
        if not self.material or not os.path.exists(self.material):
            return out
        d = os.path.dirname(self.material)
        with open(self.material, encoding="utf-8", errors="replace") as f:
            for line in f:
                p = line.split()
                if len(p) < 2:
                    continue
                if p[0] == "diffuseColor":
                    out["color"] = tuple(float(x) for x in p[1:4])
                elif p[0] == "diffuseTexture":
                    t = os.path.join(d, " ".join(p[1:]))
                    out["texture"] = t if os.path.exists(t) else None
                elif p[0] == "transparent":
                    out["alpha"] = p[1].lower() == "true"
        return out


MOODS = {
    "calm": {"mouth-corner-puller": 0.26, "eyebrows-{}-inner-up": 0.34, "eye-{}-closure": 0.10},
    "warm": {"mouth-corner-puller": 0.52, "eyebrows-{}-up": 0.14, "eyebrows-{}-inner-up": 0.28, "eye-{}-slit": 0.12, "eye-{}-closure": 0.08},
    "firm": {"mouth-compression": 0.25, "mouth-corner-puller": 0.16, "eyebrows-{}-inner-up": 0.12, "eye-{}-closure": 0.12},
    "open": {"mouth-corner-puller": 0.34, "eyebrows-{}-up": 0.26, "eyebrows-{}-inner-up": 0.28, "eye-{}-closure": 0.06},
    "worn": {"eyebrows-{}-inner-up": 0.50, "eye-{}-closure": 0.18, "mouth-corner-puller": 0.14},
}


def express(v, spec, mood, amount=1.0, uneven=0.0, r=None, moods=MOODS):
    out = v.copy()
    for name, w in moods[mood].items():
        lean = r.uniform(-uneven, uneven) if uneven else 0.0
        for side in ("left", "right") if "{}" in name else ("",):
            more = 1 + lean * {"left": 1, "right": -1}.get(side, 0)
            for race, rw in spec["race"].items():
                i, o = target(f"expression/units/{race}/{name.format(side)}")
                share = 1 + lean * np.tanh(v[i, 0:1] * 6) if not side else more
                out[i] += o * (w * rw * amount) * share
    return out


ASYMMETRY = ("brown-1", "brown-2", "cheek-1", "cheek-2", "ear-1", "ear-2", "ear-3", "ear-4", "eye-1", "eye-2", "eye-3", "eye-4", "eye-5", "eye-6", "eye-7", "eye-8", "jaw-1", "jaw-2", "jaw-3", "mouth-1", "mouth-2", "nose-1", "nose-2")


def uneven(v, r, most):
    out = v.copy()
    for name in ASYMMETRY:
        i, o = target(f"asym/asym-{name}-{r.choice('lr')}")
        out[i] += o * abs(r.gauss(0, most * (0.5 if name.startswith("eye") else 1.0)))
    return out


def limited(features, most):
    return {k: max(-most, min(most, w)) for k, w in features.items()}


def person(spec, look):
    if look.get("scans"):
        import bones

        r = random.Random("uneven " + spec["id"][:-2])
        v = express(uneven(bones.person(spec, look["scans"]), r, look["uneven"]), spec, spec["mood"], look["mood"], look["lopsided"], r, look["moods"])
        return bones.lidded(v, bones.lid_goals(spec))
    traits = {k: w * look["parts"].get(k.split("/")[0], 1.0) for k, w in spec["features"].items()}
    v = shape({**spec, "features": limited(traits, look["limit"] * (look["woman"] if spec["male"] < 0.5 else 1.0)), "fat": max(-0.5, min(look["weight"], spec["fat"]))})
    plain = shape({**spec, "features": {}, "fat": 0.1, "muscle": 0.0})
    v = plain + (v - plain) * look["power"]
    if not look.get("uneven"):
        return express(v, spec, spec["mood"], look["mood"])
    r = random.Random("uneven " + spec["id"][:-2])
    return express(uneven(v, r, look["uneven"]), spec, spec["mood"], look["mood"], look["lopsided"], r)


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def directed(spec, look):
    r = random.Random("sitting " + spec["id"][:-2])
    p = look["pose"]
    moods = look["moods"]
    spec = {**spec, "mood": r.choices(list(moods), list(moods.values()))[0]}
    spec["turn"] = math.radians(spec["yaw"]) * r.uniform(*p["return"])
    spec["nod"], spec["roll"] = math.radians(r.uniform(*p["nod"])), math.radians(r.uniform(*p["roll"]))
    woman = spec["male"] < 0.5
    spec["brows"] = r.choice(look["brows"]["women" if woman else "men"])
    spec["part"] = r.choice((-1, 1))
    return spec


class Pose:
    def __init__(self, v, turn, nod, roll):
        head = v[:13380]
        self.top = head[:, 1].max()
        near = head[head[:, 1] > self.top - 1.0]
        self.pivot = np.array([0.0, self.top - 2.15, near[:, 2].mean() - 0.15])
        self.angles = np.array([nod, turn, roll])

    def __call__(self, p):
        p = np.asarray(p, float)
        w = smooth(p[:, 1], self.top - 2.95, self.top - 1.95)
        q = p - self.pivot
        for angle, (i, j) in zip(self.angles, ((1, 2), (2, 0), (0, 1))):
            c, s = np.cos(angle * w), np.sin(angle * w)
            a, b = q[:, i].copy(), q[:, j].copy()
            q[:, i], q[:, j] = a * c - b * s, a * s + b * c
        return q + self.pivot
