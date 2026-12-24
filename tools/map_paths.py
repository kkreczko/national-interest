import collections, math
import numpy as np, shapely
from scipy import ndimage as nd
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import dijkstra
from scipy.spatial import cKDTree
from map_common import *
from map_rasters import read_index

CELL = 512
RIVER, ROAD, HIGHWAY, RAIL, MAINLINE, OIL, GAS, POWER, LANE = range(9)
MODES = {"road": 0, "rail": 1, "sea": 2, "pipeline_oil": 3, "pipeline_gas": 4, "power": 5}
STATUS = {None: 0, "reduced": 1, "restricted": 1, "disrupted": 1, "construction": 2, "offline": 3, "closed": 3}
NODE = {r["id"]: i for i, r in enumerate(REGIONS)}
BASIN = {b["id"]: i for i, b in enumerate(NETWORK["basins"])}
EDGES = NETWORK["edges"]
FINE = (RECT[2] - RECT[0]) / 8192


def densify(p, step):
    p = np.asarray(p, float)
    n = np.maximum(1, np.ceil(np.hypot(*np.diff(p, axis=0).T) / step)).astype(int)
    return np.vstack([np.linspace(a, b, k, endpoint=False) for a, b, k in zip(p, p[1:], n)] + [p[-1:]])


def smooth(p, times):
    p = np.asarray(p, float)
    for _ in range(times):
        if len(p) < 3:
            return p
        a, b = p[:-1] * .75 + p[1:] * .25, p[:-1] * .25 + p[1:] * .75
        p = np.vstack([p[:1], np.stack([a, b], 1).reshape(-1, 2), p[-1:]])
    return p


def simplify(p, tolerance):
    return np.asarray(shapely.LineString(p).simplify(tolerance).coords) if len(p) > 2 else np.asarray(p, float)


def soften(p):
    return simplify(smooth(p, 3), .025)


def bend(a, b, seed):
    a, b = np.array(a, float), np.array(b, float)
    if abs(a[0] - b[0]) > WORLD_W / 2:
        b[0] += WORLD_W * np.sign(a[0] - b[0])
    d = b - a
    rng = np.random.default_rng(seed)
    k, m = rng.uniform(-.06, .06), rng.uniform(-.025, .025)
    t = np.linspace(0, 1, max(3, int(np.hypot(*d) / 2)))[:, None]
    return a + d * t + np.array([-d[1], d[0]]) * (np.sin(t * np.pi) * k + np.sin(t * np.pi * 2) * m)


class Graph:
    def __init__(self, lines):
        pts, links, at = [], [], 0
        for l in lines:
            p = densify(np.asarray(l["pts"], float).reshape(-1, 2), 1.5)
            pts.append(p)
            links.append(np.c_[np.arange(at, at + len(p) - 1), np.arange(at + 1, at + len(p))])
            at += len(p)
        self.pts, links = np.vstack(pts), np.vstack(links)
        self.tree = cKDTree(self.pts)
        near = self.tree.query_pairs(.45, output_type="ndarray")
        last = np.cumsum([len(p) for p in pts])
        ends = np.unique(np.r_[0, last[:-1], last - 1])
        d, j = self.tree.query(self.pts[ends], 60, distance_upper_bound=10)
        ok = (d > .45) & (j < at)
        far = np.c_[np.repeat(ends[:, None], 60, 1)[ok], j[ok]]
        length = lambda e: np.hypot(*(self.pts[e[:, 0]] - self.pts[e[:, 1]]).T)
        rows = np.vstack([links, near, far])
        self.g = coo_matrix((np.concatenate([length(links) + 1e-4, length(near) + .05, length(far) * 3]), rows.T), (at, at)).tocsr()
        self.g.sum_duplicates()

    def routes(self, a, targets):
        _, start = self.tree.query(a)
        dist, prev = dijkstra(self.g, directed=False, indices=start, return_predecessors=True, limit=1500)
        out = []
        for b in targets:
            _, end = self.tree.query(b)
            if not np.isfinite(dist[end]) or dist[end] > math.dist(a, b) * 3 + 10:
                out.append(None)
                continue
            path = [end]
            while path[-1] != start:
                path.append(prev[path[-1]])
            p = self.pts[path[::-1]]
            out.append(np.vstack([[a], p, [b]]))
        return out


class Sea:
    Q = 4

    def __init__(self, world, europe):
        q = self.Q
        h, w = world.shape[0] // q, world.shape[1] // q
        lab, _ = nd.label(world[::2, ::2] == 0)
        size = np.bincount(lab.ravel())
        size[0] = 0
        self.open = np.kron(size[lab] > 1500, np.ones((2, 2), bool))[:world.shape[0], :world.shape[1]]
        water = (world[:h * q, :w * q] == 0).reshape(h, q, w, q).mean((1, 3))
        ys, xs = np.nonzero(europe[::3, ::3] == 0)
        gx, gy = ((RECT[0] + xs * 3 * FINE) / q).astype(int), ((RECT[1] + ys * 3 * FINE) / q).astype(int)
        fine = np.zeros((h, w))
        np.add.at(fine, (np.clip(gy, 0, h - 1), np.clip(gx, 0, w - 1)), 1)
        water = np.maximum(water, np.clip(fine / 40, 0, .6))
        near, wide = (nd.uniform_filter(water, n, mode="wrap") for n in (3, 7))
        cost = np.where(water < .03, 90, np.where(water < .5, 7, 1 + 2.2 * (1 - near) + .8 * (1 - wide))).ravel()
        self.h, self.w = h, w
        ids = np.arange(h * w).reshape(h, w)
        rows, cols, vals = [], [], []
        for dy, dx in ((0, 1), (1, 0), (1, 1), (1, -1)):
            a, b = ids[:h - dy].ravel(), np.roll(ids, -dx, 1)[dy:].ravel()
            rows.append(a)
            cols.append(b)
            vals.append((cost[a] + cost[b]) * .5 * math.hypot(dx, dy))
        self.g = coo_matrix((np.concatenate(vals), (np.concatenate(rows), np.concatenate(cols))), (h * w, h * w)).tocsr()
        wy, wx = np.nonzero(water > .5)
        self.wet = np.c_[wx, wy]
        self.near = cKDTree(self.wet)

    def cell(self, p):
        x, y = self.wet[self.near.query(np.asarray(p) / self.Q - .5)[1]]
        return y * self.w + x

    def tree(self, p):
        c = self.cell(p)
        return c, dijkstra(self.g, directed=False, indices=c, return_predecessors=True)[1]

    def path(self, start, prev, p, dock):
        cells = [self.cell(p)]
        while cells[-1] != start:
            cells.append(prev[cells[-1]])
            if cells[-1] < 0:
                return None
        q = np.array([(c % self.w, c // self.w) for c in cells], float) * self.Q + self.Q / 2
        jump = np.diff(q[:, 0], prepend=q[0, 0])
        q[:, 0] += np.cumsum(np.where(jump > WORLD_W / 2, -WORLD_W, np.where(jump < -WORLD_W / 2, WORLD_W, 0)))
        if dock:
            q = np.vstack([[p], q[1:]])
        return smooth(simplify(q, 2.2), 3) if len(q) > 1 else None


def ports(world, europe, sea):
    out, towns = {}, collections.defaultdict(list)
    for c in MAP["cities"]:
        towns[c["region"]].append(c)
    for i, r in enumerate(REGIONS):
        if not r["coastal"]:
            continue
        x, y = (float(v) for v in world_xy(r["city_lon"], r["city_lat"]))
        px = None
        for reach in (60, 260, 900):
            x0, y0, x1, y1 = max(0, int(x) - reach), max(0, int(y) - reach), min(WORLD_W, int(x) + reach), min(WORLD_H, int(y) + reach)
            ys, xs = np.nonzero((world[y0:y1, x0:x1] == i + 1) & nd.binary_dilation(sea.open[y0:y1, x0:x1]))
            if len(ys):
                qx, qy = xs + x0 + .5, ys + y0 + .5
                score = np.hypot(qx - x, qy - y)
                for c in towns[r["id"]]:
                    score = np.minimum(score, np.hypot(qx - c["x"], qy - c["y"]) + 14 - 6 * min(1, c["pop"] / 3e5))
                j = int(np.argmin(score))
                px, py = qx[j], qy[j]
                break
        if px is None:
            continue
        src, step, ox, oy, reach = world, 1, 0, 0, 8
        if RECT[0] + 6 < px < RECT[2] - 6 and RECT[1] + 6 < py < RECT[3] - 6:
            src, step, ox, oy, reach = europe, FINE, RECT[0], RECT[1], 24
        ex, ey = int((px - ox) / step), int((py - oy) / step)
        crop = src[max(0, ey - reach):ey + reach, max(0, ex - reach):ex + reach]
        x0, y0 = max(0, ex - reach), max(0, ey - reach)
        ys, xs = np.nonzero((crop == i + 1) & nd.binary_dilation(crop == 0))
        if not len(ys):
            continue
        j = int(np.argmin(np.hypot(xs + x0 - ex, ys + y0 - ey)))
        cx, cy = xs[j], ys[j]
        ys, xs = np.nonzero(crop == 0)
        d = np.hypot(xs - cx, ys - cy) + .5
        out[i] = (float(ox + (x0 + cx + .5) * step), float(oy + (y0 + cy + .5) * step), math.atan2(((ys - cy) / d ** 2).sum(), ((xs - cx) / d ** 2).sum()))
    return out


class Ribbons:
    def __init__(self):
        self.cells = collections.defaultdict(list)

    def add(self, p, kind, width, edge=-1):
        p = np.asarray(p, float)
        width = np.broadcast_to(width, len(p))
        keep = np.r_[True, np.hypot(*np.diff(p, axis=0).T) > 1e-4]
        p, width = p[keep], width[keep]
        if len(p) < 2:
            return
        seg = np.diff(p, axis=0)
        length = np.hypot(*seg.T)
        t = seg / length[:, None]
        n = np.c_[-t[:, 1], t[:, 0]]
        m = np.vstack([n[:1], n[:-1] + n[1:], n[-1:]])
        m /= np.maximum(np.hypot(*m.T), .35)[:, None]
        m /= np.maximum((m * np.vstack([n, n[-1:]])).sum(1), .5)[:, None]
        rows = np.c_[p, m, np.r_[0, np.cumsum(length)], width]
        key = np.floor((p[:-1] + p[1:]) / 2 / CELL).astype(int)
        cuts = np.r_[0, np.flatnonzero((np.diff(key, axis=0) != 0).any(1)) + 1, len(key)]
        for a, b in zip(cuts, cuts[1:]):
            cx = int(key[a, 0]) % (WORLD_W // CELL)
            r = rows[a:b + 1].copy()
            r[:, 0] += (cx - key[a, 0]) * CELL
            self.cells[(cx, int(key[a, 1]))].append((kind, edge, r))

    def save(self):
        index, verts, custom, faces = [], [], [], []
        vo = io = 0
        for (cx, cy), items in sorted(self.cells.items()):
            items.sort(key=lambda t: t[0])
            v, c, f, base = [], [], [], 0
            for kind, edge, r in items:
                n = len(r)
                side = np.tile([1., -1.], n)
                twice = np.repeat(r, 2, 0)
                v.append(twice[:, [0, 5, 1]])
                c.append(np.c_[twice[:, 2] * side, twice[:, 3] * side, twice[:, 4], side * (kind + 1 + (edge + 1) * 16)])
                i = np.arange(n - 1) * 2 + base
                f.append(np.c_[i, i + 1, i + 2, i + 1, i + 3, i + 2].ravel())
                base += 2 * n
            v, c, f = np.vstack(v), np.vstack(c), np.concatenate(f)
            index.append([cx, cy, vo, len(v), io, len(f)])
            vo, io = vo + len(v), io + len(f)
            verts.append(v)
            custom.append(c)
            faces.append(f)
        save_bin("ribbon_vertex.bin", np.vstack(verts).astype(np.float32))
        save_bin("ribbon_custom.bin", np.vstack(custom).astype(np.float32))
        save_bin("ribbon_index.bin", np.concatenate(faces).astype(np.int32))
        save_json("ribbons.json", {"cell": CELL, "cells": index})


def rivers(out):
    for name in ("ne_10m_rivers_europe", "ne_10m_rivers_lake_centerlines"):
        for _, parts, a in shapefile(name):
            rank = float(a.get("scalerank") or 9)
            if rank > 9 or "Lake" in a.get("featurecla", ""):
                continue
            for part in parts:
                for l in (l for g in project(shapely.LineString(part)) for l in shapely.get_parts(g)):
                    if l.geom_type == "LineString" and l.length > .5:
                        p = densify(soften(simplify(l.coords, .05)), 2.0)
                        out.add(p, RIVER, max(.035, .17 - .0155 * rank) * np.clip(.35 + np.linspace(0, 1, len(p)) * 1.2, 0, 1))


def land_routes(town):
    routes = {}
    for mode, key in (("road", "roads"), ("rail", "rails")):
        g, by, miss = Graph(MAP[key]), collections.defaultdict(list), 0
        for i, e in enumerate(EDGES):
            if e["mode"] == mode:
                by[NODE[e["a"]]].append(i)
        for a, ids in by.items():
            ends = [NODE[EDGES[i]["b"]] for i in ids]
            for i, b, p in zip(ids, ends, g.routes(town[a], [town[b] for b in ends])):
                miss += p is None
                routes[i] = bend(town[a], town[b], i) if p is None else p
        print(mode, "without a road", miss, "z", sum(map(len, by.values())), flush=True)
    return routes


def sea_routes(sea, harbour, town, where):
    routes, by = {}, collections.defaultdict(list)
    for i, e in enumerate(EDGES):
        if e["mode"] == "sea":
            a, b = (e["a"], e["b"]) if e["a"] in BASIN else (e["b"], e["a"])
            by[BASIN[a]].append((i, b))
    for b, items in by.items():
        start, prev = sea.tree(where[b])
        for i, other in items:
            h = None if other in BASIN else harbour.get(NODE[other])
            p = where[BASIN[other]] if other in BASIN else h[:2] if h else town[NODE[other]]
            p = sea.path(start, prev, p, h is not None)
            if p is not None:
                routes[i] = p
    return routes


def main():
    for key in ("roads", "rails"):
        for l in MAP[key]:
            l["pts"] = soften(np.reshape(l["pts"], (-1, 2)))
    world, europe = read_index("regions.png"), read_index("regions_europe.png")
    out = Ribbons()
    rivers(out)
    for key, kind in (("roads", ROAD), ("rails", RAIL)):
        for l in MAP[key]:
            out.add(densify(np.asarray(l["pts"], float).reshape(-1, 2), 3.0), kind, .03 if l["c"] == 1 else .02)
    town = [tuple(float(v) for v in world_xy(r["city_lon"], r["city_lat"])) for r in REGIONS]
    where = [tuple(float(v) for v in world_xy(b["lon"], b["lat"])) for b in NETWORK["basins"]]
    routes = land_routes(town)
    sea = Sea(world, europe)
    harbour = ports(world, europe, sea)
    routes |= sea_routes(sea, harbour, town, where)
    shift = {"pipeline_oil": (.25, .3), "pipeline_gas": (-.3, .25), "power": (.3, -.3)}
    for i, e in enumerate(EDGES):
        if e["mode"] in shift:
            routes[i] = bend(np.add(town[NODE[e["a"]]], shift[e["mode"]]), np.add(town[NODE[e["b"]]], shift[e["mode"]]), i)
    kinds = {"road": HIGHWAY, "rail": MAINLINE, "sea": LANE, "pipeline_oil": OIL, "pipeline_gas": GAS, "power": POWER}
    widths = {"road": .034, "rail": .034, "sea": .1, "pipeline_oil": .03, "pipeline_gas": .03, "power": .006}
    code = lambda n: NODE[n] if n in NODE else -1 - BASIN[n]
    table, coords, at, used = [], [], 0, set()
    for i, e in enumerate(EDGES):
        if i not in routes:
            print("no route", e["a"], e["b"], e["mode"])
            continue
        p, mode = routes[i], e["mode"]
        q = simplify(p, .4 if mode == "sea" else .05)
        table.append([i, code(e["a"]), code(e["b"]), MODES[mode], round(e["capacity"], 1), STATUS[e.get("status")], at, len(q)])
        coords.append(q)
        at += len(q)
        d = densify(q, 8) if mode == "sea" else densify(p, 3.0)
        if mode not in ("road", "rail"):
            out.add(d, kinds[mode], widths[mode], i)
            continue
        keys = [(mode, *sorted((tuple(np.round(a, 2)), tuple(np.round(b, 2))))) for a, b in zip(d, d[1:])]
        fresh = np.array([k not in used for k in keys])
        used.update(keys)
        for run in np.split(np.arange(len(fresh)), np.flatnonzero(np.diff(fresh)) + 1):
            if fresh[run[0]]:
                out.add(d[run[0]:run[-1] + 2], kinds[mode], widths[mode], i)
    tracks, at = [], 0
    for row, q in zip(table, coords):
        step = {0: 1.2, 1: 1.2, 2: 5.}.get(row[3])
        if step:
            d = np.r_[0, np.cumsum(np.hypot(*np.diff(q, axis=0).T))]
            n = max(2, int(math.ceil(d[-1] / step)) + 1)
            t = np.linspace(0, d[-1], n)
            tracks.append(np.c_[np.interp(t, d, q[:, 0]), np.interp(t, d, q[:, 1])])
            row += [at, n, round(float(d[-1]), 2)]
            at += n
    tracks = np.vstack(tracks).astype(np.float32)
    save_bin("tracks.bin", np.vstack([tracks, np.zeros((-len(tracks) % 512, 2), np.float32)]).reshape(-1, 512, 2))
    save_json("net.json", {"edges": table, "names": list(BASIN), "basins": np.round(where, 1).tolist(), "ports": {str(k): [round(x, 3) for x in v] for k, v in harbour.items()}})
    save_bin("net.bin", np.vstack(coords).astype(np.float32))
    out.save()


if __name__ == "__main__":
    main()
