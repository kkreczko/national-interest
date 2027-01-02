import json, math, pathlib, sys
import numpy as np
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from country_common import RAW, ROOT

SERIES = {"hit": "CRIME10", "lost": "CRIME3_C", "paying": "CRIME1", "guards": "CRIME2_C"}


def rounds():
    out = {}
    for name, key in SERIES.items():
        for x in json.loads((RAW / f"onward/{key}.json").read_text())[1]:
            if x["value"] is not None: out.setdefault((x["countryiso3code"], int(x["date"])), {})[name] = x["value"] / 100
    return {k: (v["hit"] * v["lost"], v["paying"] * v["guards"]) for k, v in out.items() if len(v) == 4}


def law(rows, k):
    x, y = (np.array([math.log(r[i]) for r in rows if r[0] > 0 and r[1 + k] > 0]) for i in (0, 1 + k))
    m = np.column_stack([np.ones_like(x), x])
    b, *_ = np.linalg.lstsq(m, y, rcond=None)
    left = y - m @ b
    error = math.sqrt((left ** 2).sum() / (len(x) - 2) / ((x - x.mean()) ** 2).sum())
    print(f"{('theft', 'guards')[k]}: logarithm of the share of sales = {b[0]:.3f} + {b[1]:.3f} (error {error:.3f}) times that of crime, {len(x)} states, explains {1 - left.var() / y.var():.2f}")
    return b[0] + left.var() / 2, b[1]


if __name__ == "__main__":
    states = {c["iso3"]: 1 - c["ind"]["rule_of_law"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    last = {}
    for (iso, year), v in sorted(rounds().items()):
        if iso in states: last[iso] = (year, *v)
    rows = [(states[i], v[1], v[2]) for i, v in last.items()]
    laws = [law(rows, k) for k in (0, 1)]
    filled = sorted(set(states) - set(last))
    start = {i: [round(x, 5) for x in (last[i][1:] if i in last else [math.exp(a + b * math.log(states[i])) for a, b in laws])] for i in sorted(states)}
    out = {
        "grows": [round(b, 3) for _, b in laws], "start": start, "filled": filled,
        "sources": {
            "read": {"start": "share of yearly sales lost to theft, and paid for guards, by the average firm, 0 for those that lost or paid nothing: World Bank Enterprise Surveys, the last round of each state; states under `filled` come from the fit below"},
            "second_hand": {},
            "fitted": {"grows": f"elasticity of both shares to crime, where crime is one less the rule of law of 2027, {len(rows)} states; tools/build_theft.py", **{f"start.{i}": "the same fit" for i in filled}},
            "physical": {}, "estimate": {},
        },
    }
    text = json.dumps(out, ensure_ascii=False)
    body = ",\n".join(f'  "{i}": {json.dumps(v)}' for i, v in start.items())
    text = "{\n" + f'"grows": {json.dumps(out["grows"])},\n"start": {{\n{body}\n}},\n"filled": {json.dumps(filled)},\n"sources": {json.dumps(out["sources"], ensure_ascii=False, indent=1)}\n' + "}\n"
    json.loads(text)
    (ROOT / "data/economy/theft.json").write_text(text)
    print(f"{len(start)} states, {len(filled)} filled")
