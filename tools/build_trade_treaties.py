import collections
import csv
import io
import itertools
import json
import statistics
import sys
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
URL = "https://www.cepii.fr/DATA_DOWNLOAD/gravity/data/Gravity_csv_V202211.zip"
TABLE = "Gravity_V202211.csv"
LAST = 2021
SERVICES = {"3", "7"}
SETUP = ROOT / "data/nations/setup.json"
LATER = ROOT / "tools/trade_treaties_later.json"
TRADE = ("FreeTrade", "CustomsUnion")


def pairs(members):
    return {tuple(sorted(p)) for p in itertools.combinations(members, 2)}


def record(path, known):
    years = collections.defaultdict(dict)
    with zipfile.ZipFile(path) as z, z.open(TABLE) as f:
        for r in csv.DictReader(io.TextIOWrapper(f, "utf-8")):
            a, b = r["iso3_o"], r["iso3_d"]
            if a < b and a in known and b in known and r["fta_wto"] == "1" and r["rta_type"] not in SERVICES:
                years[(a, b)][int(r["year"])] = True
    first = {}
    for p, v in years.items():
        if LAST not in v:
            continue
        y = LAST
        while y - 1 in v:
            y -= 1
        first[p] = y
    return first


def cover(want, allowed):
    near = collections.defaultdict(set)
    for a, b in allowed:
        near[a].add(b)
        near[b].add(a)
    left, out = set(want), []
    while left:
        group = list(min(left))
        while True:
            open_to = set.intersection(*(near[m] for m in group)) - set(group)
            best = max(sorted(open_to), key=lambda x: len(pairs(group + [x]) & left), default=None)
            if best is None or len(pairs(group + [best]) & left) == len(pairs(group) & left):
                break
            group.append(best)
        out.append(sorted(group))
        left -= pairs(group)
    return out


def main():
    known = {c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    setup = json.loads(SETUP.read_text())
    later = json.loads(LATER.read_text())
    if len(sys.argv) > 1:
        path = Path(sys.argv[1])
    else:
        path = ROOT / "target/cepii_gravity.zip"
        if not path.exists():
            urllib.request.urlretrieve(URL, path)
    own = [t for t in setup["treaties"] if not t.get("recorded")]
    unions = [t["members"] for t in own if t["kind"] == "CustomsUnion"]
    inside = set().union(*(pairs(m) for m in unions))
    have = set().union(*(pairs(t["members"]) for t in own if t["kind"] in TRADE))
    ended = {tuple(sorted(p)) for p in later["ended"]}
    first = {p: y for p, y in record(path, known).items() if p not in ended}
    for union in unions:
        for x in known - set(union):
            years = [first[p] for m in union if (p := tuple(sorted((m, x)))) in first]
            if len(years) * 2 > len(union):
                for m in union:
                    first[tuple(sorted((m, x)))] = statistics.mode(sorted(years))
    out = []
    done = set(have)
    for t in later["treaties"]:
        members = sorted({m for k in t["members"] for m in next((u["members"] for u in own if u["name"] == k and u["kind"] == "CustomsUnion"), [k])})
        assert set(members) <= known, members
        out.append({"kind": "FreeTrade", "members": members, "name": t.get("name"), "recorded": t["since"]})
        done |= pairs(members)
    by_year = collections.defaultdict(set)
    for p, y in first.items():
        by_year[y].add(p)
    for y in sorted(by_year):
        want = by_year[y] - done
        for g in cover(want, by_year[y] | inside):
            out.append({"kind": "FreeTrade", "members": g, "name": None, "recorded": y})
        done |= want
    marks = setup.setdefault("sources", {})
    for kind in marks.values():
        for key in [k for k in kind if k.startswith("treaties")]:
            del kind[key]
    marks.setdefault("read", {})["treaties"] = "year from which a trade agreement counts, CEPII Gravity 202211; for a union the usual year among its members"
    known_later = ", ".join(f"treaties.{len(own) + i}" for i in range(len(later["treaties"])))
    marks.setdefault("estimate", {})[known_later] = "year of treaties that the source does not hold, from general knowledge"
    setup["treaties"] = own + out
    SETUP.write_text(json.dumps(setup, ensure_ascii=False))
    print(f"{len(out)} treaties, {len(done - have)} pairs beyond the {len(have)} already there")


if __name__ == "__main__":
    main()
