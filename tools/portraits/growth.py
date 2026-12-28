import functools
import math

import numpy as np
import OpenImageIO as oiio
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree


def unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-9)


def box(a, r):
    for axis in (0, 1):
        pad = [(r + 1, r) if k == axis else (0, 0) for k in range(a.ndim)]
        c = np.cumsum(np.pad(a, pad, "edge"), axis=axis)
        n = a.shape[axis]
        a = (np.take(c, np.arange(2 * r + 1, 2 * r + 1 + n), axis) - np.take(c, np.arange(n), axis)) / (2 * r + 1)
    return a


@functools.lru_cache(40)
def streaks(path, side=1024):
    b = oiio.ImageBuf(path)
    s = b.spec()
    if s.width > side:
        b = oiio.ImageBufAlgo.resize(b, roi=oiio.ROI(0, side, 0, side * s.height // s.width, 0, 1, 0, s.nchannels))
    a = b.get_pixels(oiio.FLOAT)
    alpha = a[..., 3] if a.shape[2] == 4 else np.ones(a.shape[:2], np.float32)
    g = a[..., :3].mean(-1) * alpha
    g = g / (box(g, 24) + 0.02)
    gy, gx = np.gradient(g)
    xx, yy, xy = (box(box(k, 7), 7) for k in (gx * gx, gy * gy, gx * gy))
    turn = 0.5 * np.arctan2(2 * xy, xx - yy) + math.pi / 2
    sure = np.hypot(xx - yy, 2 * xy) / np.maximum(xx + yy, 1e-9)
    return np.cos(turn), np.sin(turn), sure, alpha


def look_up(a, uv):
    h, w = a.shape
    x = np.clip((uv[:, 0] % 1.0) * w, 0, w - 1).astype(int)
    y = np.clip((1 - uv[:, 1] % 1.0) * h, 0, h - 1).astype(int)
    return a[y, x]


class Sheet:
    def __init__(self, v, faces, uv, path, least=0.4, down=(0, -1, 0)):
        q = np.array([f if len(f) == 4 else [*f[:3], f[2]] for f in faces])
        t = np.array([u if len(u) == 4 else [*u[:3], u[2]] for u in uv])
        self.p, self.t = v[q], t
        n = np.cross(self.p[:, 2] - self.p[:, 0], self.p[:, 3] - self.p[:, 1])
        self.area = np.linalg.norm(n, axis=1)
        self.n = unit(n)
        self.c, mid = self.p.mean(1), t.mean(1)
        cos, sin, sure, alpha = streaks(path)
        self.alpha = np.stack([look_up(alpha, t[:, k] * 0.6 + mid * 0.4) for k in range(4)] + [look_up(alpha, mid)], 1).mean(1)
        self.picture = alpha
        a, b = t[:, 1] - t[:, 0], t[:, 3] - t[:, 0]
        flip = np.array([1.0, -1.0]) * np.array(alpha.shape[::-1])
        a, b = a * flip, b * flip
        det = a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]
        det = np.where(np.abs(det) < 1e-6, 1e-6, det)
        e1, e2 = self.p[:, 1] - self.p[:, 0], self.p[:, 3] - self.p[:, 0]
        px = (e1 * b[:, 1:2] - e2 * a[:, 1:2]) / det[:, None]
        py = (e2 * a[:, 0:1] - e1 * b[:, 0:1]) / det[:, None]
        d = unit(px * look_up(cos, mid)[:, None] + py * look_up(sin, mid)[:, None])
        weight = look_up(sure, mid) * (self.alpha > least) + 1e-3
        self.tree = KDTree(len(self.c))
        for i, c in enumerate(self.c):
            self.tree.insert(c, i)
        self.tree.balance()
        near = np.array([[x[1] for x in self.tree.find_n(c, min(14, len(self.c)))] for c in self.c])
        for _ in range(2):
            alike = np.clip((self.n[near] * self.n[:, None]).sum(-1), 0, 1) * weight[near]
            m = np.einsum("fk,fki,fkj->fij", alike, d[near], d[near])
            d = np.linalg.eigh(m)[1][:, :, 2]
            d = unit(d - self.n * (d * self.n).sum(1, keepdims=True))
        away = (d @ np.array(down, float)) if not callable(down) else (d * down(self.c)).sum(1)
        self.d = d * np.where(away < 0, -1.0, 1.0)[:, None]
        self.least = least
        self.size = np.sqrt(np.median(self.area))

    def points(self, r, n):
        w = self.area * (self.alpha > self.least * 0.6)
        f = r.choice(len(w), n, p=w / w.sum())
        a, b = r.random((2, n))
        k = np.stack([(1 - a) * (1 - b), a * (1 - b), a * b, (1 - a) * b], 1)
        uv = (self.t[f] * k[..., None]).sum(1)
        ok = look_up(self.picture, uv) > self.least
        return (self.p[f] * k[..., None]).sum(1)[ok], f[ok]

    def follow(self, at, face, length, steps):
        halves = []
        for sign in (-1, 1):
            line, here, f, d = [at], at.copy(), face.copy(), self.d[face] * sign
            live = np.ones(len(at), bool)
            for _ in range(steps):
                go = here + d * (length / steps / 2)
                for i in np.nonzero(live)[0]:
                    _, j, far = self.tree.find(go[i])
                    if far > self.size * 1.6 or self.alpha[j] < self.least * 0.6:
                        live[i] = False
                        go[i] = here[i]
                        continue
                    f[i] = j
                    go[i] = go[i] - self.n[j] * float((go[i] - self.c[j]) @ self.n[j]) * 0.8
                now = self.d[f]
                now = now * np.where((now * d).sum(1) < 0, -1.0, 1.0)[:, None]
                d = np.where(live[:, None], unit(d * 0.35 + now * 0.65), d)
                here = go
                line.append(here)
            halves.append(np.stack(line, 1))
        return np.concatenate([halves[0][:, :0:-1], halves[1]], 1)


def even(lines, steps):
    seg = np.linalg.norm(np.diff(lines, axis=1), axis=2)
    run = np.concatenate([np.zeros((len(lines), 1)), np.cumsum(seg, 1)], 1)
    total = run[:, -1]
    out = np.empty((len(lines), steps, 3))
    for i in range(len(lines)):
        x = np.linspace(0, total[i], steps)
        for k in range(3):
            out[i, :, k] = np.interp(x, run[i], lines[i, :, k])
    return out, total


def over_sheet(sheet, r, count, length, steps=9, guides=3500, lift=0.03, wild=0.012, loose=0.02, lock=0.02):
    at, f = sheet.points(r, guides)
    lines, total = even(sheet.follow(at, f, length, 10), steps)
    keep = total > length * 0.18
    lines, f = lines[keep], f[keep]
    mids = lines[:, steps // 2]
    tree = KDTree(len(mids))
    for i, m in enumerate(mids):
        tree.insert(m, i)
    tree.balance()
    at, g = sheet.points(r, count)
    near = np.array([[x[1] for x in tree.find_n(p, 2)] for p in at])
    pick = np.where(r.random(len(at)) < 0.65, near[:, 0], near[:, 1])
    same = (sheet.n[g] * sheet.n[f[pick]]).sum(1) > 0.2
    at, g, pick = at[same], g[same], pick[same]
    t = np.linspace(-1, 1, steps)
    out = lines[pick] + (at - mids[pick])[:, None]
    normal = sheet.n[g]
    middle = np.array([0.0, sheet.c[:, 1].max() - 0.9, np.median(sheet.c[:, 2])])
    normal = normal * np.where((normal * (at - middle) * np.array([1.0, 0.3, 1.0])).sum(1) < 0, -1.0, 1.0)[:, None]
    out = out + normal[:, None] * (r.random(len(at)) ** 1.5 * lift)[:, None, None]
    drift = r.normal(0, lock, (len(mids), 3))[pick]
    out = out + drift[:, None] * (np.abs(t) ** 2)[None, :, None] + r.normal(0, wild, (len(at), 3))[:, None] * t[None, :, None]
    free = r.random(len(at)) < loose
    out = out + (r.normal(0, 0.05, (len(at), 3)) + normal * 0.035)[:, None] * (free[:, None] * np.clip(t, 0, 1)[None] ** 1.6)[..., None]
    return out, t


def lids(tree, c, radius):
    found = {"up": [], "low": []}
    grid = np.linspace(-1.05, 1.05, 90) * radius
    for x in np.linspace(-0.98, 0.98, 60) * radius:
        rows = []
        for y in grid:
            hit = tree.ray_cast(Vector((c[0] + x, c[1] + y, c[2] + 1.0)), Vector((0, 0, -1)))
            inside = radius ** 2 - x ** 2 - y ** 2
            ball = c[2] + math.sqrt(inside) if inside > 0 else -99
            rows.append((hit[0] is None or hit[0].z < ball, hit))
        seen = [i for i, (o, _) in enumerate(rows) if o]
        middle = [i for i in seen if abs(grid[i]) < radius * 0.55]
        if not middle:
            continue
        a = b = middle[len(middle) // 2]
        while a > 0 and rows[a - 1][0]:
            a -= 1
        while b < len(rows) - 1 and rows[b + 1][0]:
            b += 1
        if 0 < a and b < len(rows) - 1 and rows[a - 1][1][0] is not None and rows[b + 1][1][0] is not None and b - a > 2:
            found["low"].append(tuple(rows[a - 1][1][0]))
            found["up"].append(tuple(rows[b + 1][1][0]))
    out = {}
    for k, line in found.items():
        line = np.array(line)
        for _ in range(3):
            if len(line) > 4:
                line[1:-1] = (line[:-2] + 2 * line[1:-1] + line[2:]) / 4
        out[k] = line
    return out


def lashes(rim, c, r, count, length, upper, steps=6):
    n = len(rim)
    if n < 6:
        return np.zeros((0, steps, 3))
    x = np.clip(np.sort(r.random(count)), 0.04, 0.99) * (n - 1)
    i = np.minimum(x.astype(int), n - 2)
    root = rim[i] + (rim[i + 1] - rim[i]) * (x - i)[:, None]
    side = np.sign(c[0]) if abs(c[0]) > 1e-6 else 1
    across = np.clip((root[:, 0] - c[0]) * side / (np.ptp(rim[:, 0]) / 2 + 1e-6), -1, 1)
    out = np.stack([side * (0.15 + 0.75 * across), np.full(count, -0.18 if upper else -0.75), np.full(count, 1.0 if upper else 0.55)], 1)
    out = unit(out + r.normal(0, 0.12, (count, 3)))
    size = length * r.uniform(0.65, 1.1, count) * (0.75 + 0.35 * np.clip(across, -0.6, 1))
    t = np.linspace(0, 1, steps)
    rise = np.array([0, 0.62 if upper else -0.15, 0])
    return root[:, None] + size[:, None, None] * (out[:, None] * t[None, :, None] + rise * (t ** 2)[None, :, None])


def eyeball(c, radius, turn, wide=0.49, n=64):
    cut = math.asin(wide)
    iris, front = radius * wide, radius * math.cos(cut)
    pupil = 0.0
    rows = [(iris * k, front - radius * (0.10 + 0.05 * (1 - k)), 0.150 * k, 0.0) for k in (pupil, 0.15, 0.3, 0.45, 0.6, 0.75, 0.88, 0.97)]
    rows += [(iris * 1.0, front - radius * 0.06, 0.150, 0.0), (iris * 1.005, front, 0.153, 0.02)]
    for a in np.linspace(cut + 0.03, 2.2, 26):
        rows.append((radius * math.sin(a), radius * math.cos(a), 0.153 + 0.10 * min((a - cut) / 1.1, 1.0), min((a - cut) / 0.9, 1.0)))
    ball = revolve(rows, c, turn, n)
    rc = radius * 0.66
    base = math.asin(min(iris * 1.03 / rc, 1.0))
    zero = front - rc * math.cos(base)
    cornea = revolve([(rc * math.sin(a), zero + rc * math.cos(a), 0.0, 0.0) for a in np.linspace(0, base, 14)], c, turn, n)
    return ball, cornea


def revolve(rows, c, turn, n):
    v, f, uv, tone = [], [], [], []
    for r, z, u, k in rows:
        for i in range(n):
            a = math.tau * i / n
            v.append((r * math.cos(a), r * math.sin(a), z))
            uv.append((0.707 + u * math.cos(a), 0.707 + u * math.sin(a)))
            tone.append(k)
    for j in range(len(rows) - 1):
        for i in range(n):
            k = (i + 1) % n
            f.append([j * n + i, (j + 1) * n + i, (j + 1) * n + k, j * n + k])
    return np.array(v) @ turn.T + c, f, np.array(uv), np.array(tone)


def kept(sheet, pts, r, loose):
    top = sheet.p[..., 1].max() + 0.02
    ok, close = pts[..., 1].max(1) < top, np.ones(len(pts), bool)
    for k in (0, pts.shape[1] // 2, -1):
        far = np.array([sheet.tree.find(p)[2] for p in pts[:, k]])
        ok &= far < sheet.size * 0.6 + 0.030
        close &= far < sheet.size * 0.6 + 0.075
    return pts[ok | (r.random(len(pts)) < loose * 0.5) & close & (pts[..., 1].max(1) < top + 0.03)]
