import csv
import json
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEIGHT = {0: 0.0, 1: 0.0, 2: 0.5, 3: 1.0}

def main(raw):
    known = set()
    for f in sorted((ROOT / "data").glob("countries*.json")):
        text = json.loads(f.read_text())
        rows = text if isinstance(text, list) else text.values()
        known |= {x["iso3"] for x in rows if isinstance(x, dict) and "iso3" in x}
    days = defaultdict(lambda: defaultdict(float))
    january = defaultdict(list)
    with open(raw, newline="") as f:
        for row in csv.DictReader(f):
            iso, day, level = row["Code"], row["Day"], row["School closing"]
            if len(iso) != 3 or level == "" or (known and iso not in known):
                continue
            w = WEIGHT[round(float(level))]
            days[iso][int(day[:4])] += w / 365.0
            if day.startswith("2022-01"):
                january[iso].append(w)
    out = {
        "years": {k: {str(y): round(v, 3) for y, v in sorted(days[k].items()) if v > 0.0005} for k in sorted(days)},
        "open_2022": {k: round(sum(v) / len(v), 2) for k, v in sorted(january.items()) if sum(v) > 0},
    }
    (ROOT / "data/society/closures.json").write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n")
    print(len(out["years"]), "states", {k: out["years"].get(k) for k in ["NLD", "POL", "USA", "SWE", "UGA", "IND", "BRA"]})

main(sys.argv[1])
