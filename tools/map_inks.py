import json
import math
import os
import random

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "client/map/data")
FAMILY = ["7e4238", "7d583a", "605f3c", "47593f", "4a5865", "5f4356", "365953"]
STRONG = ["a23c2b", "965624", "6c6724", "3f7038", "3b6590", "84406f", "1d7067"]
NEAR = 90.0
SIGHT = 420.0
CLEAR = 0.085
CHANGE = 10.0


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


def clear_of(me, base, gap, touch, alike, dice):
    free = [k for k, f in enumerate(FAMILY) if math.dist(lab(f), lab(STRONG[base[me]])) >= CLEAR]
    seen = {a for a in range(len(base)) if a != me and gap[a][me] < SIGHT}
    edge = {b for a in seen for b, w in touch[a].items() if w > 10} - seen - {me}
    choice = {a: free if a in seen else list(range(len(FAMILY))) for a in sorted(seen | edge)}
    best, least = None, math.inf
    for turn in range(600):
        if turn >= 40 and not any(w > 10 and me not in (a, b) and best[a] == best[b] for a in range(len(base)) for b, w in touch[a].items()):
            break
        ink = list(base)
        for a in sorted(seen):
            if ink[a] not in free or turn > 19:
                ink[a] = dice.choice(free)

        def cost(a, k):
            return CHANGE * (k != base[a]) + sum(w * alike[k][ink[b]] for b, w in touch[a].items() if b != me)

        moved = True
        while moved:
            moved = False
            for a in dice.sample(list(choice), len(choice)):
                k = min(choice[a], key=lambda k: cost(a, k))
                if cost(a, k) < cost(a, ink[a]) - 1e-9:
                    ink[a] = k
                    moved = True
        total = sum(cost(a, ink[a]) for a in choice)
        if total < least:
            best, least = ink, total
    return best, len(free)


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
    gaps = [[0.0] * count for _ in range(count)]
    for a in range(count):
        for b in range(a):
            gap = gaps[a][b] = gaps[b][a] = min(math.hypot((p[0] - q[0] + 4096) % 8192 - 4096, p[1] - q[1]) for p in spots[a] for q in spots[b])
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
    code = {i: c for c, i in index.items()}
    sight, worse = {}, {}
    for me in range(count):
        ink, free = clear_of(me, best, gaps, touch, alike, dice)
        sight[code[me]] = {code[a]: ink[a] for a in range(count) if ink[a] != best[a]}
        bad = [(code[a], code[b]) for a in range(count) for b, w in touch[a].items() if a < b and me not in (a, b) and w > 10 and ink[a] == ink[b] and best[a] != best[b]]
        if bad:
            worse[code[me]] = bad
    with open(os.path.join(DATA, "inks.json"), "w", encoding="utf-8") as f:
        json.dump({"states": {c: best[i] for c, i in index.items()}, "sight": sight}, f, separators=(",", ":"))
        f.write("\n")
    print("states", count, "neighbours in one ink", clash, "uses", [best.count(k) for k in range(len(FAMILY))])
    print("changed for a player, mean", sum(map(len, sight.values())) / count, "most", max(map(len, sight.values())), "new neighbours in one ink", worse)
    print("POL", sight["POL"])


main()
