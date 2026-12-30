import csv, io, json, pathlib, re, sys, zipfile
import numpy as np

HOME = pathlib.Path(__file__).resolve().parent.parent
SOLD = "Cannabis products for non-medical use (licensed)"
HIDDEN = "Cannabis products for non-medical use (unlicensed)"
RECORD = HOME / "data/society/cannabis_record.json"
RULES = HOME / "data/society/trade_rules.json"
BEFORE, QUARTER = 16.5 / 92, 3.0


def table(path):
    pack = zipfile.ZipFile(path)
    rows = csv.DictReader(io.TextIOWrapper(pack.open("36100124.csv"), "utf-8-sig"))
    money = {}
    for r in rows:
        if r["Prices"] != "Current prices" or not r["Seasonal adjustment"].startswith("Seasonally") or r["REF_DATE"] < "2018-10": continue
        for name in (SOLD, HIDDEN):
            if name in r.values(): money.setdefault(r["REF_DATE"], {})[name] = float(r["VALUE"])
    return {q: [round(v[SOLD]), round(v[HIDDEN])] for q, v in sorted(money.items())}


def times(n):
    open_months = QUARTER * (1 - BEFORE)
    return np.array([open_months / 2] + [open_months + QUARTER * (k + 0.5) for k in range(n - 1)])


def course(t, floor, first, months):
    street = floor + (1 - floor) * first * (1 - 1 / months) ** (t - 0.5)
    street[0] = BEFORE + (1 - BEFORE) * street[0]
    return street


def fit(t, seen, keep):
    best = None
    for months in np.arange(3, 60, 0.1):
        decay = (1 - 1 / months) ** (t - 0.5)
        share = np.where(np.arange(len(t)) == 0, 1 - BEFORE, 1.0)
        m = np.column_stack([share, share * decay])[keep]
        (floor, gap), *_ = np.linalg.lstsq(m, (seen - 1 + share)[keep], rcond=None)
        error = ((m @ (floor, gap) - (seen - 1 + share)[keep]) ** 2).sum()
        if best is None or error < best[0]: best = (error, floor, gap / (1 - floor), months)
    return best[1:]


if __name__ == "__main__":
    if len(sys.argv) > 1:
        quarters = table(sys.argv[1])
        RECORD.write_text(re.sub(r"\[\s+(\d+),\s+(\d+)\s+\]", r"[\1, \2]", json.dumps({"canada": {"opened": "2018-10-17", "unit": "million Canadian dollars a quarter, seasonally adjusted, current prices: [licensed, unlicensed], non-medical use", "quarters": quarters}, "sources": {"read": {"canada": "Statistics Canada, table 36-10-0124-01, Detailed household final consumption expenditure, Canada, quarterly; Statistics Canada Open Licence"}}}, indent=1)) + "\n")
    quarters = json.loads(RECORD.read_text())["canada"]["quarters"]
    seen = np.array([hidden / (sold + hidden) for sold, hidden in quarters.values()])
    t, every = times(len(seen)), np.ones(len(seen), bool)
    excise = next(p for p in json.loads((HOME / "data/policies.json").read_text()) if p["id"] == "excise_alcohol_tobacco")["default"]
    rules = json.loads(RULES.read_text())
    law = fit(t, seen, every)
    miss = course(t, *law) - seen
    print(f"street_left {law[0] - rules['street_excise'] * excise:.3f} at no excise, {law[0]:.3f} at the opening excise of {excise}; street_first {law[1]:.3f}; street_months {law[2]:.1f}")
    print(f"{len(seen)} quarters, misses by {100 * np.sqrt((miss ** 2).mean()):.1f} points, at most {100 * np.abs(miss).max():.1f}")
    odd = np.arange(len(seen)) % 2 == 0
    other = course(t, *fit(t, seen, odd)) - seen
    print(f"fitted on every second quarter, misses the others by {100 * np.sqrt((other[~odd] ** 2).mean()):.1f} points, at most {100 * np.abs(other[~odd]).max():.1f}")
    now = course(t, rules["street_left"][1] + rules["street_excise"] * excise, rules["street_first"], rules["street_months"]) - seen
    print(f"the rules in data miss by {100 * np.sqrt((now ** 2).mean()):.1f} points, at most {100 * np.abs(now).max():.1f}, on average {100 * now.mean():+.1f}")
