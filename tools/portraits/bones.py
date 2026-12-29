import functools
import json
import math
import os
import random
import sys

import numpy as np

import human

HERE = os.path.dirname(os.path.abspath(__file__))
SCANS = os.path.expanduser(os.environ.get("NI_HEADS", "~/.local/opt/gnm/gnm_head.npz"))
FIT = os.path.join(human.RAW, "heads.npz")
BODY = 13380
LOW, HIGH = 5.2, 5.95
MID = {"age": 25, "male": 0.5, "fat": 0.0, "muscle": 0.0, "race": {"caucasian": 1 / 3, "asian": 1 / 3, "african": 1 / 3}, "features": {}}
RIM = np.arange(13352, 13380)
SCAN_RIM = [432, 433, 1027, 1026, 1025, 1024, 1023, 1022, 1021, 1020, 1019, 1018, 1017, 1016, 620, 545, 546, 549, 552, 555, 558, 561, 562, 609, 1039, 1038, 1037, 1036, 1035, 1034, 1033, 1032, 1031, 1030, 1028, 1029, 1040, 1043, 1041, 1042]
SCAN_INNER, SCAN_OUTER = 1261, 580
MATCH = {133: 12318, 297: 12296, 343: 12297, 466: 12276, 492: 12270, 724: 12266, 733: 12261, 732: 12256, 791: 12371, 7185: 4573, 6850: 1265, 6805: 580}
LIPS = [520, 7267, 7268, 7261, 7262, 11962, 7263, 7181, 7180, 7196, 10399, 7194, 7195], [523, 7264, 7265, 7266, 7206, 7205, 10376, 7195]
SCAN_LIPS = [12281, 4578, 4629, 4628, 4632, 4635, 4638, 4641, 4623, 4620, 4617, 4614, 4611, 4607, 4608, 4567, 4564, 4609, 4613, 4615, 4619, 4621, 4640, 4636, 4633, 4631, 4625, 4626, 4579, 12275]
EAR = [((0.475, 7.405), (0.17, 3.035)), ((0.415, 7.39), (0.10, 3.02)), ((0.37, 7.355), (0.06, 3.005)), ((0.34, 7.32), (0.03, 2.965)), ((0.315, 7.27), (0.005, 2.90)), ((0.305, 7.21), (0.003, 2.83)), ((0.33, 7.10), (0.04, 2.69)), ((0.415, 6.97), (0.13, 2.585)), ((0.475, 6.885), (0.23, 2.525)), ((0.585, 6.91), (0.30, 2.52)), ((0.565, 7.335), (0.245, 3.01))]
STEPS = [(200, 20, 0), (60, 20, 0.35), (30, 10, 0.3), (15, 10, 0.25), (8, 8, 0.2), (4, 6, 0.15), (2, 5, 0.12), (1, 4, 0.10), (0.6, 4, 0.08), (0.4, 4, 0.08), (0.3, 4, 0.08), (0.3, 4, 0.08)]
FLIP = np.array([-1.0, 1.0, 1.0])


def body_faces():
    _, _, faces, _, groups = human.base()
    return [f for f, g in zip(faces, groups) if g == "body"]


def normals(p, faces):
    n = np.zeros_like(p)
    c = np.cross(p[faces[:, 2]] - p[faces[:, 0]], p[faces[:, 3]] - p[faces[:, 1]])
    for k in range(4):
        np.add.at(n, faces[:, k], c)
    n[np.abs(p[:, 0]) < 1e-3, 0] = 0
    return n / (np.linalg.norm(n, axis=1, keepdims=True) + 1e-12)


def halves(p, loop):
    c = p[loop].mean(0)
    o = sorted(loop, key=lambda i: np.arctan2(p[i, 1] - c[1], p[i, 0] - c[0]))
    a = min(range(len(o)), key=lambda k: p[o[k], 0])
    o = list(o[a:]) + list(o[:a])
    b = max(range(len(o)), key=lambda k: p[o[k], 0])
    return o[: b + 1], [o[0]] + o[b:][::-1]


def along(p):
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    return s / s[-1]


def flood(near, start, wall):
    seen, todo = {start}, [start]
    while todo:
        for j in near[todo.pop()] - wall - seen:
            seen.add(j)
            todo.append(j)
    return seen


@functools.lru_cache(None)
def neighbours():
    near = {}
    for f in body_faces():
        for a, b in zip(f, f[1:] + f[:1]):
            near.setdefault(a, set()).add(b)
            near.setdefault(b, set()).add(a)
    return near


@functools.lru_cache(None)
def other(i):
    v = human.base()[0][:BODY]
    return int(((v - v[i] * FLIP) ** 2).sum(1).argmin())


def nearest_side(p, z, y):
    d = (p[:, 2] - z) ** 2 + (p[:, 1] - y) ** 2 + 9.0 * ((p[:, 0] < 0.5) | (p[:, 0] > 1.0))
    ok = np.nonzero(d < 0.0004)[0]
    return int(ok[p[ok, 0].argmax()] if len(ok) else d.argmin())


class Scans:
    def __init__(self):
        d = np.load(SCANS)
        names = list(d["vertex_group_names"])
        self.group = lambda n: d["vertex_groups"][names.index(n)] > 0.5
        self.mirror = d["mirror_indices"]
        g = d["template_vertex_positions"].astype(float) * 10
        self.p = (g + g[self.mirror] * FLIP) / 2
        b = d["vertex_identity_basis"][:173].astype(float) * 10
        self.basis = (b + b[:, self.mirror] * FLIP) / 2
        self.eye = d["template_joint_positions"][2].astype(float) * 10
        self.eye_basis = d["joint_identity_basis"][:173, 2].astype(float) * 10
        skin = self.group("skin")
        self.skin = np.nonzero(skin)[0]
        self.outer = self.group("skin_exterior")
        self.quads = np.array([q for q in d["quads"] if skin[q].all()])
        self.tris = np.array([t for t in d["triangles"] if skin[t].all()])
        around = [[] for _ in range(len(g))]
        for k, t in enumerate(self.tris):
            for i in t:
                around[i].append(k)
        most = max(map(len, around))
        self.around = np.array([a + [-1] * (most - len(a)) for a in around])

    def move(self, turn, centre, onto):
        self.p, self.eye = (self.p - centre) @ turn + onto, (self.eye - centre) @ turn + onto
        self.basis, self.eye_basis = self.basis @ turn, self.eye_basis @ turn
        self.n = normals(self.p, self.quads)

    def closest(self, p, n):
        first = np.empty(len(p), int)
        for s in range(0, len(p), 1000):
            d = ((p[s : s + 1000, None] - self.p[self.skin][None]) ** 2).sum(2) + 0.02 * (1 - n[s : s + 1000] @ self.n[self.skin].T)
            first[s : s + 1000] = self.skin[d.argmin(1)]
        near = self.around[first]
        far, tri, share = np.full(len(p), 1e9), np.zeros(len(p), int), np.zeros((len(p), 3))
        for k in range(near.shape[1]):
            real = near[:, k] >= 0
            t = self.tris[np.where(real, near[:, k], 0)]
            a, b, c = self.p[t[:, 0]], self.p[t[:, 1]], self.p[t[:, 2]]
            u, v, w = b - a, c - a, p - a
            uu, uv, vv, wu, wv = (u * u).sum(1), (u * v).sum(1), (v * v).sum(1), (w * u).sum(1), (w * v).sum(1)
            det = uu * vv - uv**2 + 1e-18
            s, r = (vv * wu - uv * wv) / det, (uu * wv - uv * wu) / det
            m = np.clip(np.stack([1 - s - r, s, r], 1), 0, None)
            m /= m.sum(1, keepdims=True)
            d = np.where(real, (((self.p[t] * m[..., None]).sum(1) - p) ** 2).sum(1), 1e9)
            closer = d < far
            far[closer], tri[closer], share[closer] = d[closer], near[closer, k], m[closer]
        return self.tris[tri], share, np.sqrt(far)


def whole_ear(rest, use, even):
    x, y, z = rest.T
    ear = np.nonzero((use > 11995) & (use < 12420) & (x > 0.64) & (y > 6.86) & (y < 7.45) & (z > -0.05) & (z < 0.62))[0]
    inside = np.isin(np.arange(len(use)), ear)
    ring = np.nonzero(even[ear].sum(0).astype(bool) & ~inside)[0]
    both = np.r_[ear, ring]
    a = np.c_[rest[both], np.ones(len(both))]
    fit = a @ np.linalg.solve(a.T @ a + 1e-3 * np.eye(4), a.T)
    near = even[np.ix_(ear, ear)]
    edge = even[np.ix_(ear, ring)]
    spread = np.linalg.solve(np.diag(near.sum(1) + edge.sum(1) + 0.15) - near, edge)
    left = np.zeros((len(ring), len(both)))
    left[:, len(ear):] = np.eye(len(ring))
    return ear, both, fit[: len(ear)] + spread @ (left - fit[len(ear):])


def register():
    scan = Scans()
    v = human.shape(MID)
    faces = body_faces()
    every = np.unique(np.concatenate([np.array(f) for f in faces]))
    use = every[(v[every, 1] > LOW) & (v[every, 0] < 1.9) & (v[every, 0] > -1e-4)]
    mirror = every[[int(((v[every] - v[i] * FLIP) ** 2).sum(1).argmin()) for i in use]]
    at = -np.ones(len(v), int)
    at[use] = np.arange(len(use))
    back = dict(zip(mirror.tolist(), use.tolist()))
    n = len(use)
    even, odd = np.zeros((n, n)), np.zeros((n, n))
    inside = []
    for f in faces:
        if (at[f] >= 0).all():
            inside.append(at[f] if len(f) == 4 else [*at[f], at[f[0]]])
        elif not all(at[i] >= 0 or i in back for i in f):
            continue
        k = [(at[i], 1) if at[i] >= 0 else (at[back[i]], -1) for i in f]
        for a, b in zip(k, k[1:] + k[:1]):
            for (i, si), (j, sj) in ((a, b), (b, a)):
                if si > 0:
                    even[i, j], odd[i, j] = 1, sj
    inside = np.array(inside)
    share = np.maximum(even.sum(1, keepdims=True), 1)
    bend = [np.eye(n) - m / share for m in (odd, even)]
    bend = [m.T @ m for m in bend]
    wing = np.nonzero(scan.group("nose_region"))[0]
    pairs = [(a, scan_i, 1.0) for a, scan_i in {**MATCH, 7099: int(wing[scan.p[wing, 0].argmax()])}.items()]
    pairs += [(nearest_side(v, *a), nearest_side(scan.p, *b), 0.6) for a, b in EAR]
    marks = [(at[a], [b], [1.0], w) for a, b, w in pairs]
    for ours, theirs in zip(halves(v, RIM), halves(scan.p, SCAN_RIM)):
        theirs = [SCAN_INNER, *theirs[2:-2], SCAN_OUTER]
        a, b = along(v[ours]), along(scan.p[theirs])
        for i, x in zip(ours, a):
            k = min(int(np.searchsorted(b, x, "right")) - 1, len(b) - 2)
            t = (x - b[k]) / (b[k + 1] - b[k])
            marks.append((at[i], theirs[k : k + 2], [1 - t, t], 1.0))
    seam = [(a, b) for a, b in zip(SCAN_LIPS[:15], SCAN_LIPS[:14:-1])]
    b = along(np.array([scan.p[list(k)].mean(0) for k in seam]))
    for lip in LIPS:
        for i, x in zip(lip, along(v[lip])):
            k = min(int(np.searchsorted(b, x, "right")) - 1, len(b) - 2)
            t = (x - b[k]) / (b[k + 1] - b[k])
            marks.append((at[i], [*seam[k], *seam[k + 1]], [(1 - t) / 2, (1 - t) / 2, t / 2, t / 2], 1.0))
    ring = {i for lip in LIPS for i in lip}
    mouth = flood(neighbours(), 656, ring | {other(i) for i in ring})
    li, lw = np.array([m[0] for m in marks]), np.array([m[3] for m in marks])
    goal = lambda x: np.array([np.tensordot(w, x[i], 1) for _, i, w, _ in marks])
    rest = v[use]
    a, b, w = np.r_[rest[li], rest[li] * FLIP], np.r_[goal(scan.p), goal(scan.p) * FLIP], np.r_[lw, lw][:, None]
    ca, cb = (a * w).sum(0) / w.sum(), (b * w).sum(0) / w.sum()
    u, _, t = np.linalg.svd(((a - ca) * w).T @ (b - cb))
    scan.move((t.T @ np.diag([1, 1, np.sign(np.linalg.det(t.T @ u.T))]) @ u.T), cb, ca)
    lp = goal(scan.p)
    up = np.clip((rest[:, 1] - 5.45) / 0.5, 0, 1)
    middle = np.abs(rest[:, 0]) < 1e-3
    free = np.isin(use, RIM) | np.isin(use, [*mouth, *ring]) | ((use > 11995) & (use < 12420)) | (up == 0)
    now = rest.copy()
    for stiff, hold, reach in STEPS:
        weight, pull = np.zeros(n), np.zeros((n, 3))
        np.add.at(weight, li, hold * lw)
        np.add.at(pull, li, (hold * lw)[:, None] * lp)
        if reach:
            nn = normals(now, inside)
            tri, bary, far = scan.closest(now, nn)
            facing = (nn * (scan.n[tri] * bary[..., None]).sum(1)).sum(1) > 0.6
            fit = (facing & (far < reach) & scan.outer[tri].all(1) & ~free) * up
            weight += fit
            pull += fit[:, None] * (scan.p[tri] * bary[..., None]).sum(1)
        held = weight + (up == 0) + 1e-4 * (1 - up) + 1e-7
        side, rise = bend[0] * stiff + np.diag(held + 1e3 * middle), bend[1] * stiff + np.diag(held)
        pull -= weight[:, None] * rest
        pull[middle, 0] = 0
        now = rest + np.c_[np.linalg.solve(side, pull[:, :1]), np.linalg.solve(rise, pull[:, 1:])]
    print("mean distance to the scans, mm", round(float(far[fit > 0].mean() * 100), 3))
    pull = fit[:, None, None] * np.einsum("nk,mnkc->nmc", bary, scan.basis[:, tri])
    np.add.at(pull, li, (hold * lw)[:, None, None] * np.array([np.einsum("k,mkc->mc", w, scan.basis[:, i]) for _, i, w, _ in marks]))
    pull[middle, :, 0] = 0
    basis = np.concatenate([np.linalg.solve(side, pull[..., 0])[..., None], np.linalg.solve(rise, pull[..., 1:].reshape(n, -1)).reshape(n, -1, 2)], 2)
    ear, both, carry = whole_ear(rest, use, even)
    now[ear] = carry @ now[both]
    basis[ear] = np.einsum("ij,jmc->imc", carry, basis[both])
    white = np.nonzero(scan.group("left_eye") & scan.group("scleras"))[0]
    out = scan.p[white] - scan.eye
    radius = np.linalg.norm(out, axis=1)
    grows = ((scan.basis[:, white] - scan.eye_basis[:, None]) * (out / radius[:, None])).sum(2).mean(1)
    np.savez(FIT, use=use, mirror=mirror, rest=rest, mean=now, basis=basis.transpose(1, 0, 2).astype(np.float32), eye=scan.eye, eye_basis=scan.eye_basis, radius=np.median(radius), radius_basis=grows)


@functools.lru_cache(None)
def model():
    d = np.load(FIT)
    m = {k: d[k] for k in d.files}
    m["at"] = {int(i): k for k, i in enumerate(m["use"])}
    m["norms"] = json.load(open(os.path.join(HERE, "norms.json")))
    wall = set(RIM.tolist()) | {other(i) for i in RIM}
    m["pocket"] = [np.array(sorted(flood(neighbours(), i, wall))) for i in (8011, other(8011))]
    ring = {i for lip in LIPS for i in lip}
    ring |= {other(i) for i in ring}
    seen, edge, deep = set(ring), set(ring), {}
    while edge:
        edge = {j for i in edge for j in neighbours()[i] if j not in seen and j in inside_mouth(frozenset(ring))}
        seen |= edge
        deep.update({i: 1 + max(deep.values(), default=0) for i in edge})
    m["bag"] = np.array(sorted(deep)), np.array([min(deep[i] / 3, 1.0) for i in sorted(deep)])
    return m


@functools.lru_cache(None)
def inside_mouth(ring):
    return flood(neighbours(), 656, set(ring))


MARKS = {"zygion": 7572, "gonion": 7596, "euryon": 11999, "glabella": 234, "occiput": 5389, "nasion": 133, "menton": 732, "subnasale": 343, "tip": 297, "wing": 7099, "inner": 6850, "outer": 6805, "corner": 7185, "upper": 466, "lower": 492, "lid": 6785, "under": 6828, "forehead": 244, "neck": 7534, "hood": 6996}


def measures(p, eye):
    wide = lambda k: 200 * p[k][0]
    far = lambda a, b: 100 * float(np.linalg.norm(p[a] - p[b]))
    return {
        "face": wide("zygion"), "jaw": wide("gonion"), "skull": wide("euryon"), "depth": far("glabella", "occiput"), "height": far("nasion", "menton"), "nose": far("nasion", "subnasale"),
        "lower": far("subnasale", "menton"), "wings": wide("wing"), "canthi": wide("inner"), "fissure": far("inner", "outer"), "pupils": 200 * eye[0], "mouth": wide("corner"),
        "tip": far("subnasale", "tip"), "neck": wide("neck"), "lips": far("upper", "lower"), "bridge": 100 * float(p["nasion"][2] - p["inner"][2]), "opening": far("lid", "under"),
        "ridge": 100 * float(p["glabella"][2] - p["nasion"][2]), "slope": 100 * float(p["forehead"][2] - p["glabella"][2]),
        "reach": 100 * float(p["tip"][2] - p["inner"][2]), "hood": 100 * float(p["hood"][2] - eye[2]),
    }


def measured(v):
    return measures({k: v[i] for k, i in MARKS.items()}, v[eye_points()[0]].mean(0))


@functools.lru_cache(None)
def eye_points():
    _, _, faces, _, groups = human.base()
    return [np.unique([i for f, g in zip(faces, groups) if g == f"helper-{s}-eye" for i in f]) for s in "lr"]


def wanted(group, woman, r):
    n = model()["norms"]
    size = r.gauss(0, 1)
    out = {}
    for k, mean in n["groups"][group].items():
        lean = max(-1.5, min(1.5, 0.45 * size + 0.89 * r.gauss(0, 1)))
        out[k] = mean[woman] + (lean + n["lean"].get(k, 0.0)) * n["spread"][k][woman]
    return out


def between(a, b):
    face = np.nonzero((human.base()[0][:BODY, 1] > 6.1) & (human.base()[0][:BODY, 1] < 8.0) & (human.base()[0][:BODY, 2] > 0.3))[0]
    p, q = a[face], b[face]
    cp, cq = p.mean(0), q.mean(0)
    size = ((p - cp) * (q - cq)).sum() / ((p - cp) ** 2).sum()
    rest = human.base()[0][:BODY]
    w = human.smooth(rest[:, 1], 5.95, 6.25) * human.smooth(rest[:, 2], -0.1, 0.4)
    return ((a - cp) * size + cq - b) * w[:, None]


@functools.lru_cache(None)
def softness():
    return between(*(human.shape({**MID, "age": 32, "male": male})[:BODY] for male in (0.0, 0.5)))


@functools.lru_cache(None)
def kinship(race):
    a, b = (human.shape({**MID, "age": 32, "race": {"caucasian": 0.0, "asian": 0.0, "african": 0.0, k: 1.0}})[:BODY] for k in (race, "caucasian"))
    apart = np.minimum(*(np.linalg.norm((b - (b[i] + b[j]) / 2) * [0.75, 1.0, 0.5], axis=1) for i, j in ((MARKS["inner"], MARKS["outer"]), (other(MARKS["inner"]), other(MARKS["outer"])))))
    return between(a, b) * human.smooth(apart, 0.10, 0.24)[:, None]


def sampled(goal, r, loose, field, most=2.6):
    m = model()
    more = {k: field[i] for k, i in MARKS.items()}
    at = {k: m["at"][i] for k, i in MARKS.items()}
    slack = m["norms"]["slack"]

    def read(x):
        p = {k: m["mean"][i] + x @ m["basis"][:, i] + more[k] for k, i in at.items()}
        got = measures(p, m["eye"] + x @ m["eye_basis"])
        return np.array([got[k] / slack[k] for k in slack])

    x = np.r_[[r.gauss(0, loose) for _ in range(170)], 0, 0, 0]
    t = np.array([goal[k] / slack[k] for k in slack])
    for _ in range(4):
        here = read(x)
        j = np.stack([(read(x + 0.1 * e) - here) / 0.1 for e in np.eye(len(x))], 1)
        j[:, 170:] = 0
        x = np.clip(x + j.T @ np.linalg.solve(j @ j.T + np.eye(len(t)), t - here), -most, most)
    return x


def ball(v, points):
    p = v[points]
    lo, hi = p.min(0), p.max(0)
    radius = (hi[1] - lo[1]) / 2
    return np.array([(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, hi[2] - radius]), radius


def head(body, x):
    m = model()
    p = m["mean"] + np.tensordot(x, m["basis"], 1)
    new = body.copy()
    rest = human.base()[0]
    ring = (m["rest"][:, 1] > 5.6) & (m["rest"][:, 1] < 6.0) & (np.abs(m["rest"][:, 0]) < 0.8)
    shift = (body[m["use"][ring]] - p[ring]).mean(0) * [0, 1, 1]
    w = human.smooth(m["rest"][:, 1], LOW + 0.25, HIGH)[:, None]
    for i, flip in ((m["use"], 1.0), (m["mirror"], FLIP)):
        new[i] = body[i] * (1 - w) + (p + shift) * flip * w
    eye, radius = m["eye"] + x @ m["eye_basis"] + shift, float(m["radius"] + x @ m["radius_basis"])
    skin = np.r_[m["use"], m["mirror"]]
    helpers = np.setdiff1d(np.nonzero(rest[:, 1] > LOW - 1.5)[0], np.arange(BODY))
    for s in range(0, len(helpers), 800):
        i = helpers[s : s + 800]
        d = ((rest[i, None] - rest[skin][None]) ** 2).sum(2)
        k = np.argpartition(d, 90, 1)[:, :90]
        d = np.take_along_axis(d, k, 1)
        near = np.exp(-d / (2 * np.maximum(0.05, 0.6 * np.sqrt(d.min(1, keepdims=True))) ** 2)) + 1e-9
        new[i] = body[i] + ((new - body)[skin][k] * (near / near.sum(1, keepdims=True))[..., None]).sum(1)
    bag, deep = m["bag"]
    lips = new[[MARKS["corner"], other(MARKS["corner"])]].mean(0)
    new[bag] += deep[:, None] * (lips - [0, 0, 0.12] + (new[bag] - lips) * [0.45, 0.35, 0.2] - new[bag])
    for points, pocket, flip in zip(eye_points(), m["pocket"], (1.0, FLIP)):
        c, old = ball(body, points)
        for i, k in ((points, 1.0), (pocket, 0.94)):
            new[i] = eye * flip + (body[i] - c) * (radius / old * k)
    return new


@functools.lru_cache(None)
def lid_fields():
    out = {}
    for k, name in (("lid", "expression/units/caucasian/eye-left-opened-up"), ("under", "eyes/l-eye-height2-incr")):
        i, o = human.target(name)
        i, y = np.asarray(i), np.asarray(o)[:, 1]
        ok = (i < BODY) & ((y > 0) if k == "lid" else (y < 0))
        i, y = i[ok], y[ok]
        y = y / y[np.nonzero(i == MARKS[k])[0][0]]
        y = y * (1 - human.smooth(human.base()[0][i, 1] - human.base()[0][MARKS["lid"], 1], 0.05, 0.14))
        out[k] = i, np.clip(y, 0, 1.25), np.array([other(j) for j in i])
    return out


def frame(v, side=0):
    a, b = (v[other(MARKS[k]) if side else MARKS[k]] for k in ("inner", "outer"))
    flat = (b - a) * [1.0, 1.0, 0.0]
    x = flat / np.linalg.norm(flat)
    y = np.array([-x[1], x[0], 0.0]) * (-1 if side else 1)
    return (a + b) / 2, np.stack([x, y, np.array([0.0, 0.0, 1.0])]), np.linalg.norm(b - a)


@functools.lru_cache(None)
def socket_form(race, male):
    v = human.shape({**MID, "age": 32, "male": male, "race": {"caucasian": 0.0, "asian": 0.0, "african": 0.0, race: 1.0}})[:BODY]
    c, turn, size = frame(v)
    q = (v - c) @ turn.T / size
    rest = human.base()[0][:BODY]
    high = np.where(q[:, 1] > 0, q[:, 1] / 0.95, q[:, 1] / 0.50)
    i = np.nonzero((rest[:, 0] > 0.02) & (rest[:, 2] > 0.7) & (np.hypot(q[:, 0] / 0.95, high) < 1))[0]
    i = np.setdiff1d(i, model()["pocket"][0])
    w = 1 - human.smooth(np.hypot(q[i, 0] / 0.95, high[i]), 0.55, 1.0)
    return i, q[i], w, np.array([other(j) for j in i])


def socketed(v, race, male, much):
    out = v.copy()
    if not much:
        return out
    i, q, w, m = socket_form(race, male)
    for side, at in enumerate((i, m)):
        c, turn, size = frame(v, side)
        goal = q * size @ turn + c
        out[at] += (goal - v[at]) * (w * much)[:, None]
    return out


@functools.lru_cache(None)
def rims():
    lower, upper = sorted(halves(human.base()[0], RIM), key=lambda k: human.base()[0][k, 1].mean())
    return {(k, side): np.array([other(i) for i in line] if side else line) for k, line in (("lid", upper), ("under", lower)) for side in (0, 1)}


def margin(v, k, side, x):
    line = v[rims()[k, side]]
    line = line[np.argsort(line[:, 0])]
    return float(np.interp(x, line[:, 0], line[:, 1]))


def seat(v, side):
    c, radius = ball(v, eye_points()[side])
    return c - [0.0, 0.0, 0.012], radius * 0.985


def iris(v, side, gaze):
    c, radius = seat(v, side)
    return c + 0.91 * radius * np.array([math.sin(gaze[0]) * math.cos(gaze[1]), math.sin(gaze[1]), math.cos(gaze[0]) * math.cos(gaze[1])])


def lidded(v, goal, gaze=(0.0, 0.0), more=None):
    out = v.copy()
    for side, points in enumerate(eye_points()):
        c, _ = ball(out, points)
        mark = other(MARKS["under"]) if side else MARKS["under"]
        drop = [0, np.clip(out[mark, 1] + goal["under"] / 100 - c[1], -0.022, 0.01), 0]
        for i in (points, model()["pocket"][side]):
            out[i] += drop
        c = c + drop
        seen = iris(out, side, gaze)
        for k, sign in (("lid", 1.0), ("under", -1.0)):
            i, w, m = lid_fields()[k]
            at = m if side else i
            field = dict(zip(at.tolist(), w.tolist()))
            line = rims()[k, side]
            order = np.argsort(out[line, 0])
            much = float(np.interp(seen[0], out[line[order], 0], [field.get(int(j), 0.0) for j in line[order]]))
            lack = (seen[1] + (goal[k] + (more[side][k] if more else 0.0)) / 100 * sign - margin(out, k, side, seen[0])) / max(much, 0.5)
            was = out[at] - c
            now = was + np.stack([0 * w, w * lack, 0 * w], 1)
            now[:, 2] = np.where(w > 0.02, np.sqrt(np.maximum((was[:, 1:] ** 2).sum(1) - now[:, 1] ** 2, (0.8 * was[:, 2]) ** 2)), now[:, 2])
            out[at] = now + c
    return out


def character(spec):
    r = random.Random("bones " + spec["id"][:-2])
    return wanted(spec["id"].split("_")[0], spec["male"] < 0.5, r), r


def lid_goals(spec):
    r = random.Random("lids " + spec["id"][:-2])
    n = model()["norms"]["lids"]
    group, old, woman = spec["id"].split("_")[0], max(spec["age"] - 40, 0) / 31, spec["male"] < 0.5
    goal = {k: n[k][group][woman] + max(-1.3, min(1.3, r.gauss(0, 1))) * n["spread"][k] + old * n["age"][k] for k in ("lid", "under")}
    return {k: min(max(x, n["within"][k][0]), n["within"][k][1]) for k, x in goal.items()}


def surface(p, q, at, wide):
    d = ((p[:, :2] - at) ** 2).sum(1)
    near = np.nonzero(d < (4 * wide) ** 2)[0]
    w = np.exp(-d[near] / (2 * wide**2)) + 1e-9
    a = np.c_[np.ones(len(near)), p[near, :2] - at]
    return np.linalg.solve((a * w[:, None]).T @ a + 1e-9 * np.eye(3), (a * w[:, None]).T @ np.c_[p[near, 2], q[near]])[0]


def brow_line(v, p, q, spec, wide=0.012):
    n = model()["norms"]["brow"]
    group, woman = spec["id"].split("_")[0], int(spec["male"] < 0.5)
    r = random.Random("brow " + spec["id"][:-2])
    lift, arch = (max(-0.6 if woman else -1.4, min(1.4, r.gauss(0, 1))) * n["spread"][k] for k in ("lift", "arch"))
    front = (p[:, 2] > v[MARKS["outer"], 2] - 0.35) & (p[:, 1] > v[MARKS["outer"], 1]) & (p[:, 1] < v[MARKS["outer"], 1] + 0.6)
    p, q = p[front], q[front]
    lines = []
    for side in (0, 1):
        sign = -1 if side else 1
        inner, outer = (v[other(MARKS[k]) if side else MARKS[k]] for k in ("inner", "outer"))
        c = v[eye_points()[side]].mean(0)
        rim = lambda x: np.array([x, margin(v, "lid", side, x), surface(p, q, (x, margin(v, "lid", side, x) + 0.02), wide)[0]])
        found = []
        for k, at in (("pupil", rim(c[0])), ("outer", rim(c[0] + sign * 0.06)), ("end", outer)):
            goal = n["groups"][n["like"].get(group, group)][k][woman] + lift + arch * {"outer": 1.0, "end": 0.5}.get(k, 0.0)
            ys = at[1] + np.linspace(0.04, 0.34, 61)
            rows = np.array([surface(p, q, (at[0], y), wide) for y in ys])
            far = np.sqrt((ys - at[1]) ** 2 + (rows[:, 0] - at[2]) ** 2)
            i = min(int(np.argmax(far >= goal / 100)) if (far >= goal / 100).any() else 60, 60)
            found.append((at[0], ys[i]))
        (ax, ay), (_, by), (dx, dy) = found
        ay = min(ay - n["level"][woman] / 100 - arch / 200, max(ay, by) - n["under"][woman] / 100)
        found = [(inner[0] - sign * 0.09, ay - 0.006), (inner[0], ay), *found, (dx + sign * 0.085, dy - n["tail"][woman] / 100)]
        rest = np.array([surface(p, q, at, wide)[1:3] for at in found])
        lines.append(np.c_[np.abs(rest[:, 0]), rest[:, 1]])
    line = (lines[0] + lines[1]) / 2
    x = np.linspace(line[:, 0].min(), line[:, 0].max(), 24)
    return np.c_[x, np.polyval(np.polyfit(line[:, 0], line[:, 1], 2, w=[0.7, 1.0, 1.5, 1.2, 1.0, 0.5]), x)]


def glance(v, pose, camera):
    c = np.mean([v[i].mean(0) for i in eye_points()], 0)
    here, *ahead = pose(np.array([c, *(c + 0.1 * np.eye(3))]))
    turn = (np.array(ahead) - here) / 0.1
    d = turn @ (np.asarray(camera) - here)
    return math.atan2(d[0], d[2]), math.atan2(d[1], math.hypot(d[0], d[2]))


def slender(v, most):
    neck, jaw = (abs(v[MARKS[k], 0] - v[other(MARKS[k]), 0]) for k in ("neck", "gonion"))
    if neck <= most * jaw:
        return v
    y = human.base()[0][:, 1]
    w = human.smooth(-y, -6.50, -6.10) * human.smooth(y, 5.05, 5.60)
    out, middle = v.copy(), v[[MARKS["neck"], other(MARKS["neck"])]].mean(0)
    size = most * jaw / neck
    out[:, 0] = middle[0] + (v[:, 0] - middle[0]) * (1 + (size - 1) * w)
    out[:, 2] = middle[2] + (v[:, 2] - middle[2]) * (1 + (size - 1) * 0.5 * w)
    return out


def person(spec, look):
    goal, r = character(spec)
    body = human.shape({**spec, "features": {}, "fat": 0.0, "muscle": 0.0, "age": 32})
    aged = human.shape({**spec, "features": {}, "fat": max(-0.4, min(look["stout"][spec["male"] < 0.5], spec["fat"]))}) - body
    woman = spec["male"] < 0.5
    soft = look["soft"] * r.uniform(0.6, 1.4) if woman else 0.0
    field = softness() * soft + look["kin"] * sum(kinship(k) * spec["race"].get(k, 0.0) for k in ("asian", "african"))
    v = head(body, sampled(goal, r, look["loose"] * (look["even"] if woman else 1.0), field)) + aged * look["aged"]
    v[:BODY] += field
    v = slender(v, look["neck"][woman])
    race, much = model()["norms"]["lids"]["socket"][spec["id"].split("_")[0]]
    return socketed(v, race, spec["male"], min(much * r.uniform(0.85, 1.15), 1.0))


def eased(spec, v, wide=0.30):
    rest = human.base()[0]
    plain = human.shape({**spec, "features": {}, "fat": 0.0, "muscle": 0.0, "age": 32})
    top = np.nonzero((rest[:BODY, 1] > 6.75) & (rest[:BODY, 2] < 1.45))[0]
    faces = np.array([f for f in body_faces() if len(f) == 4])
    n = normals(plain[:BODY], faces)
    out = plain.copy()
    near = np.nonzero(rest[:, 1] > 4.0)[0]

    def spread(value):
        return np.concatenate([(lambda w: w @ value / w.sum(1, keepdims=True))(np.exp(-((rest[near[k : k + 600], None] - rest[top][None]) ** 2).sum(2) / (2 * wide**2)) + 1e-9) for k in range(0, len(near), 600)])

    out[near] += spread(v[top] - plain[top])
    lack = np.maximum(((v[top] - out[top]) * n[top]).sum(1), 0)
    out[near] += spread(np.c_[lack[:, None] * n[top] * 1.5])
    return out


def hairline(spec, v):
    rest = human.base()[0][:BODY]
    line = np.nonzero((np.abs(rest[:, 0]) < 1e-3) & (rest[:, 1] > 7.5) & (rest[:, 1] < 8.45) & (rest[:, 2] > 0.8))[0]
    line = line[np.argsort(rest[line, 1])]
    far = np.linalg.norm(v[line] - v[MARKS["nasion"]], axis=1) * 100
    return float(np.interp(character(spec)[0]["hairline"], far, rest[line, 1]))


if __name__ == "__main__":
    register()
