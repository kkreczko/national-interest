import json, math, sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
RAW = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/labour"
OUT = ROOT / "data" / "economy" / "labour.json"
FIRST, LAST, SPAN, DRAWS = 1991, 2019, 10, 400


def surveys():
    out = {}
    for r in json.loads((RAW / "wb_SL.UEM.TOTL.NE.ZS.json").read_text())[1]:
        if r["value"] is not None and len(r["countryiso3code"]) == 3:
            out.setdefault(r["countryiso3code"], {})[int(r["date"])] = r["value"] / 100
    return out


def windows(table, known):
    out = []
    for iso, years in table.items():
        if iso not in known: continue
        mean = lambda t: [years[k] for k in (t - 1, t, t + 1) if k in years]
        for t in range(FIRST, LAST + 1 - SPAN):
            a, b = mean(t), mean(t + SPAN)
            if len(a) >= 2 and len(b) >= 2: out.append((iso, sum(a) / len(a), sum(b) / len(b)))
    return out


def line(x, y):
    slope, flat = np.polyfit(x, y, 1)
    return -math.log(max(slope, 0.01)) / SPAN, flat / (1 - slope)


def main():
    known = {c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text()) if c["ind"]["population"] >= 1e6}
    rows = windows(surveys(), known)
    names, x, y = np.array([r[0] for r in rows]), np.array([r[1] for r in rows]), np.array([r[2] for r in rows])
    pace, level = line(x, y)
    many = sorted(set(names))
    rng = np.random.default_rng(1)
    place = {i: np.flatnonzero(names == i) for i in many}
    tries = []
    for _ in range(DRAWS):
        pick = np.concatenate([place[many[k]] for k in rng.integers(0, len(many), len(many))])
        tries.append(line(x[pick], y[pick]))
    wide = np.array(tries).std(axis=0)
    book = json.loads(OUT.read_text())
    book["usual"] = {"level": round(float(level), 3), "pace": round(float(pace), 3)}
    note = f"line of unemployment after ten years on unemployment now, three-year means, {len(rows)} windows of {len(many)} states with a million people, 1991-2019, national surveys, World Bank SL.UEM.TOTL.NE.ZS"
    book["sources"].setdefault("fitted", {})["usual.pace"] = f"part of the distance to the common level closed in a year, standard error {wide[0]:.3f}: {note}"
    book["sources"]["fitted"]["usual.level"] = f"level to which it returns, standard error {wide[1]:.3f}: {note}"
    print(book["usual"], wide, len(rows), len(many))
    return book


if __name__ == "__main__":
    result = main()
    keys = [k for k in result if k != "sources"]
    lines = [f' "{k}": {json.dumps(result[k])}' for k in keys]
    marks = json.dumps({k: result["sources"][k] for k in ("read", "second_hand", "fitted", "physical", "estimate") if k in result["sources"]}, indent=1, ensure_ascii=False).replace("\n", "\n ")
    OUT.write_text("{\n" + ",\n".join(lines) + f',\n "sources": {marks}\n}}\n')
