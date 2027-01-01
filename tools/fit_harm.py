import collections, csv, datetime, math, pathlib, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw"
EVENTS = RAW / "homewar/ucdp/GEDEvent_v26_1.csv"
YEARS = (2024, 2025)
REACH = 40
WINDOW, NEAR, NEED = 45, 25, 6
DAMAGE = {2023: 152, 2024: 176, 2025: 195}
HOUSING = 0.14
MET, MONTHS = 20, 46
SHARE = 0.02539
GAME = {"people": 39.0e6, "line": 1980, "strikes": 609, "bare": 954, "whole_line": 0.68, "whole_strikes": 0.872, "kill": 4.45, "strike": 0.407}


def day(r):
    return datetime.date.fromisoformat(r["date_start"][:10]).toordinal()


def place(r):
    return float(r["longitude"]) * 111.32 * math.cos(math.radians(48.5)), float(r["latitude"]) * 110.57


def events():
    csv.field_size_limit(10**9)
    with EVENTS.open(encoding="utf-8-sig") as f:
        return [r for r in csv.DictReader(f) if r["country"] == "Ukraine" and int(r["year"]) >= 2022 and r["type_of_violence"] in "13"]


def line(fights, t):
    seen = collections.defaultdict(list)
    for d, x, y in fights:
        if abs(d - t) <= WINDOW: seen[int(x // NEAR), int(y // NEAR)].append((x, y))
    out = []
    for (i, j), pts in seen.items():
        about = [q for a in (-1, 0, 1) for b in (-1, 0, 1) for q in seen.get((i + a, j + b), ())]
        for p in {(round(x, 1), round(y, 1)) for x, y in pts}:
            if sum(math.hypot(p[0] - q[0], p[1] - q[1]) < NEAR for q in about) >= NEED: out.append(p)
    return out


def main():
    rows = events()
    fights = [(day(r), *place(r)) for r in rows if int(r["deaths_a"]) + int(r["deaths_b"]) > 0 and r["where_prec"] in "12"]
    lines, sums = {}, []
    for year in YEARS:
        near = far = loose = 0
        for r in rows:
            if int(r["year"]) != year: continue
            loose += int(r["deaths_unknown"])
            dead = int(r["deaths_civilians"])
            if not dead: continue
            if r["where_prec"] not in "12":
                loose += dead
                continue
            t = day(r) // 30 * 30
            if t not in lines: lines[t] = line(fights, t)
            x, y = place(r)
            if min(math.hypot(x - a, y - b) for a, b in lines[t]) <= REACH: near += dead
            else: far += dead
        part = near / (near + far)
        sums.append((near + loose * part, far + loose * (1 - part)))
        print(f"{year}: civilians killed within {REACH} km of the line {near}, farther {far}, place or kind unknown {loose}; shared out {sums[-1][0]:.0f} and {sums[-1][1]:.0f}")
    on, off = (sum(s[k] for s in sums) / len(sums) for k in (0, 1))
    a, b = min(DAMAGE), max(DAMAGE)
    grown = HOUSING * (1 - DAMAGE[a] / DAMAGE[b]) / (b - a)
    print(f"a year: {on:.0f} by fire along the line, {off:.0f} by strikes; homes damaged {100 * grown:.2f}% of all")
    g = GAME
    kill = g["kill"] * on / g["line"]
    homes = grown * g["people"] / (on + off)
    print(f"kill {kill:.2f} m2, strike {g['strike'] * off / g['strikes']:.3f}")
    print(f"homes of {homes:.0f} people for one killed: ruin {kill * homes / g['whole_line']:.0f} m2, homes {off * homes / g['bare'] / g['whole_strikes']:.0f}")
    print(f"mend {MET / DAMAGE[b] * HOUSING / MONTHS / SHARE:.4f}")
    print(f"bomb {(89 / 6.86) ** (2 / 3):.1f}")


if __name__ == "__main__":
    main()
