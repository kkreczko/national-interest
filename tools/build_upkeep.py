import json, math, pathlib, statistics, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/works"
YEARS = [2000, 2008, 2014, 2022, 2027]
SERIES = {"roads": "LP.LPI.INFR.XQ", "loss": "EG.ELC.LOSS.ZS", "water": "SH.H2O.SMDW.ZS", "often": "IC.FRM.INFRA.IN2", "long": "IC.FRM.INFRA.IN3_C"}
FIELDS = ["roads", "loss", "water", "dark"]
BOUND = {"roads": (0.05, 0.95), "loss": (0.02, 0.4), "water": (0.05, 0.98), "dark": (0.0002, 0.2)}

def fetch(series):
    path = RAW / f"{series}.json"
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["curl", "-sS", "-A", "curl", "-o", str(path), f"https://api.worldbank.org/v2/country/all/indicator/{series}?format=json&per_page=20000&date=1998:2025"], check=True)
        time.sleep(1)
    out = {}
    for x in json.loads(path.read_text())[1]:
        if x["value"] is not None and x["countryiso3code"]: out.setdefault(x["countryiso3code"], {})[int(x["date"])] = x["value"]
    return out

def near(t, year): return t[min(t, key=lambda y: (abs(y - year), -y))]
def least(rows, ys):
    n = len(rows[0])
    a = [[sum(r[i] * r[j] for r in rows) for j in range(n)] + [sum(r[i] * y for r, y in zip(rows, ys))] for i in range(n)]
    for i in range(n):
        p = max(range(i, n), key=lambda k: abs(a[k][i]))
        a[i], a[p] = a[p], a[i]
        for k in range(n):
            if k != i:
                f = a[k][i] / a[i][i]
                a[k] = [u - f * v for u, v in zip(a[k], a[i])]
    b = [a[i][n] / a[i][i] for i in range(n)]
    mean = statistics.mean(ys)
    left = sum((y - sum(u * v for u, v in zip(r, b))) ** 2 for r, y in zip(rows, ys))
    return b, 1 - left / sum((y - mean) ** 2 for y in ys)
def clamp(k, x): return min(max(x, BOUND[k][0]), BOUND[k][1])

income = {c["iso3"]: math.log(max(c["ind"]["gdp_pc_ppp"], 300) / 20000) for c in json.loads((ROOT / "data/world/countries.json").read_text())}
raw = {k: fetch(s) for k, s in SERIES.items()}
known = {
    "roads": {c: {y: (v - 1) / 4 for y, v in t.items()} for c, t in raw["roads"].items()},
    "loss": {c: {y: v / 100 for y, v in t.items()} for c, t in raw["loss"].items()},
    "water": {c: {y: v / 100 for y, v in t.items()} for c, t in raw["water"].items()},
    "dark": {c: {y: n * raw["long"][c][y] * 12 / 8760 for y, n in t.items() if y in raw["long"].get(c, {}) and n * raw["long"][c][y] > 0} for c, t in raw["often"].items()},
}
known = {k: {c: t for c, t in v.items() if c in income and t} for k, v in known.items()}
seen = [(c, y, v) for c, t in known["dark"].items() if c in known["loss"] for y, v in t.items()]
alone, close = least([[1, near(known["loss"][c], y)] for c, y, _ in seen], [math.log(v) for _, _, v in seen])
print(f"hours without power on grid losses: ln = {alone[0]:.3f} + {alone[1]:.3f} * loss, r2 {close:.2f}, {len(seen)} surveys")
start = {str(y): {} for y in YEARS}
guess = {}
for k in FIELDS:
    form = math.log if k == "dark" else (lambda x: x)
    cases = [(income[c], form(near(t, 2022))) for c, t in known[k].items()]
    guess[k], fit = least([[1, x] for x, _ in cases], [y for _, y in cases])
    print(f"{k}: {len(known[k])} states known, {len(income) - len(known[k])} from income, fit {guess[k][0]:.3f} + {guess[k][1]:.3f} ln(income / 20000), r2 {fit:.2f}")
for y in YEARS:
    for c in sorted(income):
        row = []
        for k in FIELDS:
            t = known[k].get(c)
            x = near(t, y) if t else guess[k][0] + guess[k][1] * income[c]
            row.append(round(clamp(k, x if t or k != "dark" else math.exp(x)), 4))
        start[str(y)][c] = row
lines = [f'"{y}": {{\n' + ",\n".join(f'"{c}": {json.dumps(v)}' for c, v in t.items()) + "\n}" for y, t in start.items()]
filled = {k: sorted(c for c in income if c not in known[k]) for k in FIELDS}
(ROOT / "data/economy/upkeep_start.json").write_text('{\n"fields": ' + json.dumps(FIELDS) + ',\n"filled": ' + json.dumps(filled) + ',\n"starts": {\n' + ",\n".join(lines) + "\n}\n}\n")
