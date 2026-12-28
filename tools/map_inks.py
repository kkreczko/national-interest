import json
import math
import os
import random

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "client/map/data")
FAMILY = ["7e4238", "7d583a", "605f3c", "47593f", "4a5865", "5f4356", "365953"]
NEAR = 90.0


def load(name):
    with open(os.path.join(DATA, name), encoding="utf-8") as f:
        return json.load(f)


def lab(code):
    code = code.lstrip("#")
    c = [int(code[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    r, g, b = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    m = [0.4122 * r + 0.5363 * g + 0.0515 * b, 0.2119 * r + 0.6807 * g + 0.1074 * b, 0.0883 * r + 0.2817 * g + 0.6300 * b]
    m = [x ** (1 / 3) for x in m]
    return (0.2105 * m[0] + 0.7936 * m[1] - 0.0041 * m[2], 1.9780 * m[0] - 2.4286 * m[1] + 0.4506 * m[2], 0.0259 * m[0] + 0.7828 * m[1] - 0.8087 * m[2])


def unlike(a, b):
    x, y = lab(a), lab(b)
    turn = abs(math.atan2(x[2], x[1]) - math.atan2(y[2], y[1]))
    return min(turn, 2 * math.pi - turn) / math.pi


def main():
    atlas = load("atlas.json")
    index = {c[0]: i for i, c in enumerate(atlas["countries"])}
    owner = [index[r[1]] for r in atlas["regions"]]
    count = len(index)
    touch = [{} for _ in range(count)]
    for key in load("borders.json"):
        a, b = (owner[int(k)] for k in key.split("-"))
        if a != b:
            touch[a][b] = touch[b][a] = 12.0
    spots = [[] for _ in range(count)]
    for i, r in enumerate(atlas["regions"]):
        spots[owner[i]].append((r[6], r[7]))
    for a in range(count):
        for b in range(a):
            gap = min(math.hypot((p[0] - q[0] + 4096) % 8192 - 4096, p[1] - q[1]) for p in spots[a] for q in spots[b])
            if b not in touch[a] and gap < NEAR:
                touch[a][b] = touch[b][a] = 3.0
    second = [{n for m, w in touch[a].items() if w > 10 for n, v in touch[m].items() if v > 10 and n != a} for a in range(count)]
    taste = []
    for i, c in enumerate(atlas["countries"]):
        far = [unlike(c[3], f) for f in FAMILY]
        order = sorted(far)
        taste.append([order.index(x) * (4.0 + 0.8 * min(len(spots[i]), 20)) for x in far])
    alike = [[8.0 if f == g else max(0.0, 1.0 - math.dist(lab(f), lab(g)) / 0.1) for g in FAMILY] for f in FAMILY]
    dice = random.Random(4)
    best, least = None, math.inf
    for _ in range(200):
        ink = [dice.randrange(len(FAMILY)) for _ in range(count)]
        moved = True
        while moved:
            moved = False
            for a in dice.sample(range(count), count):
                def cost(k):
                    return taste[a][k] + sum(w * alike[k][ink[b]] for b, w in touch[a].items()) + 0.4 * sum(ink[b] == k for b in second[a])
                k = min(range(len(FAMILY)), key=cost)
                if cost(k) < cost(ink[a]) - 1e-9:
                    ink[a] = k
                    moved = True
        total = sum(taste[a][ink[a]] + 0.5 * sum(w * alike[ink[a]][ink[b]] for b, w in touch[a].items()) for a in range(count))
        if total < least:
            best, least = ink, total
    clash = sum(best[a] == best[b] and w > 10 for a in range(count) for b, w in touch[a].items()) // 2
    with open(os.path.join(DATA, "inks.json"), "w", encoding="utf-8") as f:
        json.dump({c: best[i] for c, i in index.items()}, f, separators=(",", ":"))
        f.write("\n")
    print("states", count, "neighbours in one ink", clash, "uses", [best.count(k) for k in range(len(FAMILY))])
    print({c: best[index[c]] for c in ["POL", "DEU", "CZE", "SVK", "UKR", "BLR", "LTU", "LVA", "RUS", "HUN", "AUT", "SWE", "DNK", "ROU", "MDA", "CHE", "NLD", "FRA"]})


main()
