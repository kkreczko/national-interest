import csv
import json
import math
import random
import statistics
import sys
from collections import defaultdict
from pathlib import Path

RAW = Path(sys.argv[1] if len(sys.argv) > 1 else "data/raw")
YEARS = 20
QUIET = 5
NAMES = {"Bosnia-Herzegovina": "BIH", "Russia (Soviet Union)": "RUS", "Yemen (North Yemen)": "YEM", "DR Congo (Zaire)": "COD", "Iran": "IRN", "Syria": "SYR", "Egypt": "EGY", "Cambodia (Kampuchea)": "KHM", "Serbia (Yugoslavia)": "SRB", "Vietnam (North Vietnam)": "VNM", "South Vietnam": "VNM", "Laos": "LAO", "Congo": "COG", "Ivory Coast": "CIV", "Turkey": "TUR", "Zimbabwe (Rhodesia)": "ZWE", "Kingdom of eSwatini (Swaziland)": "SWZ", "Myanmar (Burma)": "MMR", "Gambia": "GMB", "Kyrgyzstan": "KGZ", "Macedonia, FYR": "MKD", "Venezuela": "VEN", "Somalia": "SOM", "Israel": "ISR"}


def bank(key):
    rows = json.loads((RAW / "afterwar" / f"wb_{key}.json").read_text())[1]
    names = {r["country"]["value"]: r["countryiso3code"] for r in rows if r["countryiso3code"]}
    return {(r["countryiso3code"] or r["country"]["id"], int(r["date"])): r["value"] for r in rows if r["value"] is not None}, names


def wars(names):
    out = defaultdict(set)
    for r in csv.DictReader(open(RAW / "homewar/ucdp/UcdpPrioConflict_v26_1.csv")):
        for place in r["location"].split(", "):
            iso = NAMES.get(place) or names.get(place)
            if iso and r["intensity_level"] == "2":
                out[iso].add(int(r["year"]))
    return out


def episodes():
    aid, names = bank("DT.ODA.ODAT.KD")
    donors, _ = bank("NY.GNP.MKTP.KD")
    out = []
    for iso, years in sorted(wars(names).items()):
        for end in sorted(years):
            if any(end + n in years for n in range(1, QUIET + 1)) or ("OED", end) not in donors or aid.get((iso, end), 0) <= 0:
                continue
            base = aid[(iso, end)] / donors[("OED", end)]
            again = min((y for y in years if y > end), default=9999)
            path = {n: aid[(iso, end + n)] / donors[("OED", end + n)] / base for n in range(-3, YEARS + 1) if end + n < again and aid.get((iso, end + n), 0) > 0 and ("OED", end + n) in donors}
            out.append((iso, end, path))
    return out


def fade(group):
    points = [(n, math.log(statistics.median(v))) for n in range(1, YEARS + 1) if len(v := [p[n] for _, _, p in group if n in p]) >= 5]
    return math.exp(sum(n * y for n, y in points) / sum(n * n for n, _ in points))


def show(title, group):
    print(f"{title}: {len(group)} wars")
    print("  aid of the last year of the war = 1, median by year after it:", " ".join(f"{statistics.median(v):.2f}({len(v)})" for n in range(1, YEARS + 1) if (v := [p[n] for _, _, p in group if n in p])))
    dice = random.Random(1)
    draws = sorted(fade([dice.choice(group) for _ in group]) for _ in range(1000))
    print(f"  kept from year to year: {fade(group):.3f}, 90% of redraws {draws[50]:.3f} to {draws[949]:.3f}")


if __name__ == "__main__":
    found = episodes()
    show("all wars that ended", found)
    show("aid had grown in the war by at least 1/0.7", [e for e in found if e[2].get(-3, 1) < 0.7])
