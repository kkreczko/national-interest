import json, math, os

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SOURCE = os.path.join(ROOT, "client/map/map.json")
ATLAS = os.path.join(ROOT, "client/map/data/atlas.json")
OUT = os.path.join(ROOT, "client/map/data/borders.json")
TOLERANCE = 0.18


def thin(pts):
    keep = [False] * len(pts)
    keep[0] = keep[-1] = True
    todo = [(0, len(pts) - 1)]
    while todo:
        a, b = todo.pop()
        (ax, ay), (bx, by) = pts[a], pts[b]
        size = math.hypot(bx - ax, by - ay)
        far, at = 0.0, -1
        for i in range(a + 1, b):
            x, y = pts[i]
            d = math.hypot(x - ax, y - ay) if size < 1e-9 else abs((bx - ax) * (ay - y) - (ax - x) * (by - ay)) / size
            if d > far:
                far, at = d, i
        if far > TOLERANCE:
            keep[at] = True
            todo += [(a, at), (at, b)]
    return [p for p, k in zip(pts, keep) if k]


def main():
    source = json.load(open(SOURCE, encoding="utf-8"))
    index = {r[0]: i for i, r in enumerate(json.load(open(ATLAS, encoding="utf-8"))["regions"])}
    out = {}
    for b in source["borders_country"] + source["borders_region"]:
        a, z = index[b.get("ra", b["a"])], index[b.get("rb", b["b"])]
        flat = b["pts"]
        line = thin(list(zip(flat[::2], flat[1::2])))
        out.setdefault("%d-%d" % (min(a, z), max(a, z)), []).append([round(v, 1) for p in line for v in p])
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(out, f, separators=(",", ":"))
    print(len(out), "granic,", sum(len(x) // 2 for v in out.values() for x in v), "punktów,", os.path.getsize(OUT), "bajtów")


main()
