import json
import os
import sys

import numpy as np

import bones
import human
import people


def apart(v, group, woman):
    n = bones.model()["norms"]
    source = lambda k: n["from"][group].get(k, ["estimate"] * 2)[woman]
    return {k: ((x - n["groups"][group][k][woman]) / n["spread"][k][woman], source(k) != "estimate") for k, x in bones.measured(v).items()}


def line(rows, k, published):
    d = [t[k][0] for t in rows if t[k][1] == published]
    return f"{len(d):6}{np.mean(d):9.2f} /{np.std(d):6.2f}" if d else f"{0:6}{'-':>9}  {'-':>6}"


if __name__ == "__main__":
    look = json.load(open(os.path.join(bones.HERE, "treatments.json")))
    known = lambda t: os.path.exists(os.path.join(human.MH, "targets", t + ".target"))
    step = int(sys.argv[1]) if len(sys.argv) > 1 else 0
    everyone = list(people.everyone(known))
    chosen = everyone[::step] if step else [s for s in everyone if s["id"] in look["samples"]]
    ways = {"without scans": {**look["face"], **look["real"]["face"], "scans": None}, "with scans": {**look["face"], **look["real"]["face"]}}
    table = {way: [apart(human.person({**s, "mood": "calm"}, face), s["id"].split("_")[0], int(s["male"] < 0.5)) for s in chosen] for way, face in ways.items()}
    for published in (True, False):
        print("against published values" if published else "against our own estimates", "(heads, mean distance / spread, in standard deviations)")
        print(f"{'':10}" + "".join(f"{way:>23}" for way in ways))
        for k in table["with scans"][0]:
            print(f"{k:10}" + "".join(line(rows, k, published) for rows in table.values()))
        d = {way: np.abs([x for t in rows for x, p in t.values() if p == published]) for way, rows in table.items()}
        print("all: " + ", ".join(f"{way} mean {x.mean():.2f}, beyond 2: {100 * (x > 2).mean():.0f} %" for way, x in d.items()))
