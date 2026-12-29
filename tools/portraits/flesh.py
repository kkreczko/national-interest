import math

import numpy as np

EYE = np.array([0.308, 7.284, 1.39])


def soft(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def noise(p, seed=0):
    i = np.floor(p).astype(np.int64)
    f = p - i
    f = f * f * f * (f * (f * 6 - 15) + 10)
    out = np.zeros(len(p))
    for k in range(8):
        c = np.array([k & 1, k >> 1 & 1, k >> 2 & 1])
        n = i + c
        h = (n[:, 0] * 374761393 + n[:, 1] * 668265263 + n[:, 2] * 1274126177 + seed * 1103515245) & 0xFFFFFFFF
        h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
        h = ((h ^ (h >> 16)) & 0xFFFF) / 32767.5 - 1
        out += h * np.prod(np.where(c == 1, f, 1 - f), 1)
    return out


def layers(p, seed=0, n=3):
    return sum(noise(p * 2 ** k, seed + k) * 0.5 ** k for k in range(n))


def groove(d, w):
    return np.exp(-(d / w) ** 2) - 0.35 * np.exp(-((np.abs(d) - 2.1 * w) / (1.2 * w)) ** 2)


def near(q, c, r):
    return np.exp(-(((q - np.array(c)) / np.array(r)) ** 2).sum(1))


def path(x, y, points):
    best, along = np.full(len(x), 9.0), np.zeros(len(x))
    n = len(points) - 1
    for k, ((ax, ay), (bx, by)) in enumerate(zip(points, points[1:])):
        dx, dy = bx - ax, by - ay
        t = np.clip(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy), 0, 1)
        d = np.hypot(x - ax - t * dx, y - ay - t * dy)
        s = np.sign((x - ax) * dy - (y - ay) * dx)
        closer = d < np.abs(best)
        best = np.where(closer, d * np.where(s == 0, 1, s), best)
        along = np.where(closer, (k + t) / n, along)
    return best, along


def mirrored(q, r, most):
    lean = r.normal(0, most, 3)
    return np.abs(q[:, 0]) * (1 + lean[0] * np.sign(q[:, 0])), q[:, 1] + lean[1] * q[:, 0], q[:, 2]


def furrows(q, age, woman, seed):
    r = np.random.default_rng(seed)
    a = np.clip((age - 26) / 45, 0, 1) * (0.6 if woman else 1.0)
    front = soft(q[:, 2], 0.15, 0.5)
    x, y, z = mirrored(q, r, 0.03)
    wave = noise(q * 5.0, seed + 11)
    fine = noise(q * 16.0, seed + 12)
    out = np.zeros(len(q))
    lines = np.linspace(7.55, 7.80, 4 if age > 45 else 3) + r.normal(0, 0.010, 4 if age > 45 else 3)
    for k, line in enumerate(lines):
        bend = line + 0.030 * np.cos(x * 6.0) + 0.020 * wave + 0.006 * fine
        reach = soft(-x, -0.52, -0.30) * front * (0.55 + 0.45 * noise(q * np.array([4.0, 1.0, 1.0]) + k * 7, seed + 13))
        out -= groove(y - bend, 0.0075 + 0.003 * a) * reach * r.uniform(0.5, 1.0) * 0.0115 * a ** 1.3
    for side in (-1, 1):
        d = q[:, 0] - side * (0.050 + 0.10 * (y - 7.36)) - 0.008 * wave
        out -= groove(d, 0.010) * soft(y, 7.32, 7.37) * soft(-y, -7.52, -7.42) * front * 0.008 * a * a * r.uniform(0.1, 1.1)
    u, w = np.hypot(np.maximum(x - 0.445, 0), np.maximum(1.345 - z, 0)), y - 7.275
    far, turn = np.hypot(u, w), np.arctan2(w, u + 1e-6)
    fan = np.cos((turn + 0.12 * wave) * 9.0 + r.uniform(0, 6)) ** 6
    out -= fan * soft(far, 0.025, 0.06) * soft(-far, -0.24, -0.09) * soft(-np.abs(turn), -1.1, -0.75) * (x > 0.44) * 0.0075 * a
    ex, ey = x - EYE[0], y - EYE[1]
    ring = np.hypot(ex / 0.205, (ey + 0.01) / 0.150)
    under = soft(-ey, 0.02, 0.07) * front
    out -= groove((ring - 1.05 - 0.05 * wave) * 0.16, 0.012) * under * (0.0025 + 0.011 * a * a)
    out += np.exp(-((ring - 0.86) / 0.13) ** 2) * under * 0.011 * a * a
    for k in range(3):
        out -= groove((ring - 0.72 - 0.10 * k - 0.05 * fine) * 0.16, 0.0045) * under * 0.0030 * a * a
    d, s = path(x + 0.008 * wave, y, [(0.155, 6.985), (0.215, 6.90), (0.285, 6.78), (0.335, 6.66), (0.350, 6.56)])
    out -= groove(d, 0.024) * soft(s, 0.0, 0.25) * soft(-s, -1.0, -0.5) * front * (0.0015 + 0.014 * a * a + 0.004 * a)
    d, s = path(x + 0.006 * wave, y, [(0.292, 6.565), (0.318, 6.49), (0.325, 6.38)])
    out -= groove(d, 0.018) * soft(s, 0.0, 0.3) * soft(-s, -1.0, -0.3) * front * 0.010 * a * a
    pleat = np.cos(q[:, 0] * 105 + 2.6 * fine) ** 4 * front
    out -= pleat * np.exp(-((y - 6.79) / 0.045) ** 2) * soft(-x, -0.26, -0.18) * 0.0042 * max(a - 0.35, 0)
    neck = soft(-y, -6.10, -5.98)
    for k, line in enumerate((5.93, 5.78, 5.62)):
        bend = line - 0.16 * soft(x, 0.0, 0.75) + 0.022 * wave
        out -= groove(y - bend, 0.017) * neck * soft(z, 0.1, 0.5) * (0.002 + 0.008 * a * a) * r.uniform(0.5, 1.0) * (0.55 + 0.45 * noise(q * 3.0 + k, seed + 18))
    crepe = noise(q * np.array([13.0, 34.0, 13.0]), seed + 15) * neck + noise(q * np.array([30.0, 17.0, 24.0]), seed + 16) * front * 0.55 * (1 - neck)
    out += np.minimum(crepe, 0.1) * 0.0050 * a * a
    cord = np.exp(-((x - 0.17 - 0.12 * (y - 5.8)) / 0.030) ** 2) * neck * soft(z, 0.2, 0.6)
    out += cord * 0.030 * max(a - 0.45, 0)
    out += layers(q * 3.4, seed + 17, 3) * 0.0045
    return out


def lumps(q, age, seed):
    a = np.clip((age - 30) / 41, 0, 1)
    x, y, z = np.abs(q[:, 0]), q[:, 1], q[:, 2]
    jowl = near(np.stack([x, y, z], 1), (0.42, 6.33, 0.95), (0.13, 0.11, 0.30))
    chin = near(np.stack([x, y, z], 1), (0.0, 6.08, 0.95), (0.30, 0.10, 0.30))
    return jowl * 0.055 * a * (1 + 0.25 * np.sign(q[:, 0]) * (1 if seed % 2 else -1)) + chin * 0.040 * a


UPPER = [(0.0, 6.682), (0.024, 6.684), (0.055, 6.697), (0.081, 6.705), (0.111, 6.701), (0.145, 6.690), (0.178, 6.675), (0.207, 6.655), (0.234, 6.636), (0.254, 6.618)]
LOWER = [(0.0, 6.489), (0.057, 6.495), (0.130, 6.514), (0.187, 6.543), (0.228, 6.567), (0.249, 6.581), (0.257, 6.602)]


def vermilion(q):
    x = np.abs(q[:, 0])
    up, low = (np.interp(x, *zip(*line)) for line in (UPPER, LOWER))
    edge = 0.012
    return soft(up - q[:, 1], -edge, edge) * soft(q[:, 1] - low, -edge * 1.6, edge * 1.6) * soft(-x, -0.262, -0.215) * soft(q[:, 2], 1.1, 1.2)


def zones(q):
    x = np.abs(q[:, 0])
    p = np.stack([x, q[:, 1], q[:, 2]], 1)
    front = soft(q[:, 2], 0.3, 0.7)
    out = {
        "cheek": near(p, (0.42, 6.93, 1.28), (0.15, 0.15, 0.40)),
        "nose": np.maximum(near(p, (0.0, 6.95, 1.65), (0.11, 0.10, 0.16)), near(p, (0.13, 6.90, 1.55), (0.06, 0.07, 0.10))),
        "ear": near(p, (0.78, 7.15, 0.45), (0.10, 0.32, 0.30)) * soft(x, 0.68, 0.76),
        "chin": near(p, (0.0, 6.28, 1.45), (0.16, 0.10, 0.25)),
        "forehead": soft(p[:, 1], 7.46, 7.60) * front * soft(-x, -0.60, -0.35),
        "under": np.exp(-((np.hypot((x - 0.285) / 0.19, (p[:, 1] - 7.17) / 0.075)) ** 2)) * front,
        "lid": np.exp(-((np.hypot((x - EYE[0]) / 0.21, (p[:, 1] - 7.29) / 0.12)) ** 4)) * front,
        "neck": soft(-p[:, 1], -6.10, -5.95),
    }
    out["shine"] = np.maximum(out["forehead"] * soft(-x, -0.38, -0.10), np.maximum(out["nose"], near(p, (0.0, 7.15, 1.55), (0.07, 0.25, 0.2))))
    return out


def tints(q, spec, fair, shadow, seed):
    r = np.random.default_rng(seed + 5)
    z = zones(q)
    age = np.clip((spec["age"] - 30) / 41, 0, 1)
    woman = spec["male"] < 0.5
    blotch, fleck = layers(q * 5.0, seed + 21, 3), layers(q * 24.0, seed + 25, 2)
    red = 0.75 * z["cheek"] + 0.9 * z["nose"] + 0.9 * z["ear"] + 0.35 * z["chin"] + 0.28 * z["lid"] + 0.35 * z["neck"] * age
    red = np.clip(red * (0.75 + 0.9 * blotch) + 0.42 * blotch + 0.30 * fleck, -0.6, 1.6) * (0.45 + 0.55 * fair) * (0.7 if woman else 1.0) * (0.45 if spec["race"].get("asian", 0) > 0.7 else 1.0)
    c = np.ones((len(q), 3))
    c *= 1 + red[:, None] * np.array([0.030, -0.165, -0.135])
    dark = z["under"] * (0.45 + 0.55 * age) * (0.55 if woman else 0.85)
    c *= 1 - dark[:, None] * np.array([0.20, 0.23, 0.17])
    c *= 1 + (0.05 * z["forehead"] * np.array([[1.0, 1.0, 0.7]]).T).T if not woman else 1.0
    c *= 1 + 0.062 * blotch[:, None] + 0.060 * fleck[:, None]
    c *= 1 - shadow[:, None] * (0.75 + 0.5 * fleck[:, None]) * np.array([0.30, 0.235, 0.16]) * (0.55 + 0.45 * fair)
    vein = 1 - np.abs(noise(q * 17.0 + 0.5 * layers(q * 30.0, seed + 31, 2)[:, None], seed + 32))
    vein = soft(vein, 0.93, 0.99) * np.clip(z["cheek"] * 0.8 + z["nose"], 0, 1) * age * fair
    c *= 1 + vein[:, None] * np.array([-0.02, -0.20, -0.17])
    crease = noise(q * np.array([62.0, 7.0, 7.0]), seed + 35)
    lips = vermilion(q) * (0.92 + 0.30 * fleck + 0.42 * crease + 0.30 * soft(q[:, 1], 6.60, 6.63))
    c *= 1 - lips[:, None] * (np.array([0.09, 0.27, 0.22]) if woman else np.array([0.08, 0.15, 0.12])) * (0.55 + 0.45 * fair) * (1 - 0.35 * age)
    c *= 1 - vermilion(q)[:, None] * np.array([0.34, 0.36, 0.30]) * (0.9 if fair < 0.3 else 0.0)
    face = np.nonzero((q[:, 1] > 6.1) & (q[:, 1] < 8.3) & (q[:, 2] > 0.3) & (z["lid"] < 0.2) & (z["nose"] < 0.1) & (vermilion(q) < 0.05))[0]
    marks = [(r.uniform(0.010, 0.030), np.array([0.16, 0.24, 0.28]) * r.uniform(0.5, 1.1), 0.55) for _ in range(int(26 * age * age))]
    marks += [(r.uniform(0.006, 0.011), np.array([0.45, 0.55, 0.55]) * (0.6 if woman else 1.0) * r.uniform(0.6, 1.1), 0.25) for _ in range(r.integers(2, 6))]
    if fair > 0.9:
        marks += [(r.uniform(0.004, 0.008), np.array([0.09, 0.16, 0.20]) * r.uniform(0.4, 1.1), 0.4) for _ in range(150 if r.random() < 0.4 else 45)]
    rough = noise(q * 60.0, seed + 41)
    for size, tone, ragged in marks:
        at = q[face[r.integers(len(face))]]
        close = np.nonzero(np.abs(q - at).max(1) < size * 2)[0]
        d = np.linalg.norm(q[close] - at, axis=1) / size + ragged * rough[close]
        c[close] *= 1 - soft(-d, -1.0, -0.55)[:, None] * tone
    return np.clip(c, 0.05, 1.6)


def gloss(q, spec, seed):
    z = zones(q)
    woman = spec["male"] < 0.5
    out = 0.53 + 0.05 * layers(q * 9.0, seed + 51, 3) + 0.045 * layers(q * 27.0, seed + 55, 2)
    out -= (0.10 if woman else 0.15) * z["shine"] + 0.04 * z["cheek"] - 0.03 * z["under"] - 0.05 * z["neck"] + (0.13 if woman else 0.06) * vermilion(q)
    return np.clip(out, 0.28, 0.70)


def pores(q, spec):
    z = zones(q)
    woman = spec["male"] < 0.5
    out = 0.55 + 0.75 * z["cheek"] + 0.9 * z["nose"] + 0.4 * z["chin"] + 0.25 * z["forehead"] - 0.28 * z["lid"] - 0.3 * z["neck"]
    return np.clip(out * (0.72 if woman else 1.0), 0.1, 1.5)


def brow(q, woman, r):
    side = np.sign(q[:, 0])
    x = np.abs(q[:, 0]) + side * r["lean"]
    y = q[:, 1] + side * r["tilt"] * 0.012
    half = np.interp(x, (0.04, 0.09, 0.20, 0.36, 0.50, 0.59), (0.020, 0.034, 0.036, 0.029, 0.018, 0.007)) * r["bulk"] * (0.84 if woman else 1.0)
    mid = np.interp(x, r["line"][:, 0], r["line"][:, 1]) + 0.9 * half
    d = (y - mid) / half
    body = np.exp(-np.abs(d) ** 3 * 0.9) * soft(x, r["start"], r["start"] + 0.075) * soft(-x, -0.60, -0.50)
    patch = 0.78 + 0.45 * noise(q * 26.0, r["seed"])
    stray = 0.045 * np.exp(-(d / 1.9) ** 2) * soft(x, 0.03, 0.10) * soft(-x, -0.62, -0.52)
    return (np.clip(body * patch, 0, 1) + (0.3 if woman else 1.0) * stray) * soft(q[:, 2], 0.9, 1.05), d, x


def brow_flow(woman, r, sizes):
    def flow(q, n):
        _, d, x = brow(q, woman, r)
        side = np.sign(q[:, 0])
        along = soft(x, 0.07, 0.24)
        up = (1 - along) * 0.45 + along * (0.42 - 0.62 * soft(x, 0.36, 0.55)) - np.clip(d, -1, 1) * 0.50 * along
        out = 0.25 + 0.85 * along
        go = np.stack([side * out, up, -0.35 * out], 1)
        length = sizes * (0.50 + 0.65 * along - 0.35 * soft(x, 0.42, 0.58))
        return go, length, np.full(len(q), 0.16)

    return flow


def brow_seed(r, woman, age, line):
    old = max(age - 45, 0) / 26
    return {"line": line, "lean": r.uniform(-0.008, 0.008), "tilt": r.uniform(-1, 1), "bulk": r.uniform(0.82, 1.18) * (1 + (-0.15 if woman else 0.10) * old) * (1.0 if woman else 1.12), "start": r.uniform(0.045, 0.085), "seed": r.randrange(9999)}
