import json, subprocess, sys, zipfile

import build_energy as BE
from build_accounts import STARTS, WORLD
from country_common import FOLD, ROOT, absent

FILE = ROOT / "data/world/energy_use.json"
FLOWS = {"1": "output", "2": "use", "3": "imports", "4": "exports"}
SERIES = {f"26-{n}-TJ": ("natural_gas", f) for n, f in FLOWS.items()} | {f"7-{n}-TJ": ("coal", f) for n, f in FLOWS.items()} | {f"14-{n}-TJ": ("lignite_heat", f) for n, f in FLOWS.items()} \
    | {f"14-{n}-MT": ("lignite", f) for n, f in FLOWS.items()} | {"2-12-BKWH": ("electricity", "output"), "2-2-BKWH": ("electricity", "use"), "2-9-BKWH": ("electricity", "lost"), "2-3-BKWH": ("electricity", "imports"), "2-4-BKWH": ("electricity", "exports"),
        "5-2-TBPD": ("oil", "use"), "53-1-TBPD": ("oil", "output")}
OFFICE = {("crude_oil", "output"): ("PPRD", "O4100_TOT"), ("crude_oil", "use"): ("GIC", "O4100_TOT"), ("crude_oil", "imports"): ("IMP", "O4100_TOT"), ("crude_oil", "exports"): ("EXP", "O4100_TOT"),
          ("oil_products", "output"): ("TO_RPI_RO", "O4000XBIO"), ("oil", "imports"): ("IMP", "O4000XBIO"), ("oil", "exports"): ("EXP", "O4000XBIO")}
URL = "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/nrg_bal_c?format=JSON&lang=EN&nrg_bal={}&siec={}&unit=GWH"
AGENCY, UNION = "US Energy Information Administration", "Eurostat, nrg_bal_c"
ORDER = ("natural_gas", "oil", "crude_oil", "oil_products", "coal", "electricity")


def place(balance, fuel): return BE.HERE / f"{balance}.{fuel}.json"


def fetch():
    BE.fetch()
    for balance, fuel in set(OFFICE.values()):
        if not place(balance, fuel).exists(): subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "120", "-o", str(place(balance, fuel)), URL.format(balance, fuel)], check=True)


def agency():
    out = {}
    z = zipfile.ZipFile(BE.HERE / "INTL.zip")
    for line in z.open(z.namelist()[0]):
        if b'.A"' not in line[:60]: continue
        j = json.loads(line)
        a = j.get("series_id", "..").split(".")[1].split("-")
        key = SERIES.get("-".join((*a[:2], a[-1]))) if len(a) == 4 else None
        if key: out.setdefault(key, {})[BE.CODES.get(a[2], a[2])] = {int(y): float(v) for y, v in j["data"] if isinstance(v, (int, float))}
    return out


def office():
    codes, out = {c["iso2"]: c["iso3"] for c in json.loads(WORLD.read_text())} | {"EL": "GRC", "UK": "GBR"}, {}
    for key, name in OFFICE.items():
        j = json.loads(place(*name).read_text())
        places, times = (list(j["dimension"][k]["category"]["index"]) for k in ("geo", "time"))
        for k, v in j["value"].items():
            g, t = divmod(int(k), len(times))
            if places[g] in codes: out.setdefault(key, {}).setdefault(codes[places[g]], {})[int(times[t])] = v / 1000
    return out


def tables():
    eia, eu, net = agency(), office(), BE.RULES["net"]
    barrel = 365 * BE.RULES["tonne"] * BE.RULES["toe"] / 1000
    out = {k: {} for k in ORDER}
    for flow in FLOWS.values():
        out["natural_gas"][flow] = {i: {y: v * net["gas"] / 3600 for y, v in d.items()} for i, d in eia["natural_gas", flow].items()}
        coal = {"heat": eia["coal", flow], "mined": {}, "lignite_heat": eia["lignite_heat", flow], "lignite": eia["lignite", flow]}
        out["coal"][flow] = {i: BE.heated(coal, i) for i in coal["heat"]}
        out["electricity"][flow] = {i: {y: v + (eia["electricity", "lost"].get(i, {}).get(y, 0) if flow == "use" else 0) for y, v in d.items()} for i, d in eia["electricity", flow].items()}
    for i, d in BE.shale().items():
        for y, v in d.items():
            for flow in ("use", "output"): out["coal"][flow].setdefault(i, {})[y] = out["coal"][flow].get(i, {}).get(y, 0) + v
    for flow in ("use", "output"): out["oil"][flow] = {i: {y: v * barrel for y, v in d.items()} for i, d in eia["oil", flow].items()}
    for good in ("natural_gas", "coal", "electricity", "oil"): folded(out[good])
    out["crude_oil"] = {flow: eu["crude_oil", flow] for flow in FLOWS.values()}
    made, crude = eu["oil_products", "output"], out["crude_oil"]
    trade = {flow: {i: {y: max(0, v - crude[flow].get(i, {}).get(y, 0)) for y, v in d.items()} for i, d in eu["oil", flow].items()} for flow in ("imports", "exports")}
    use = {i: {y: max(0, v + trade["imports"].get(i, {}).get(y, 0) - trade["exports"].get(i, {}).get(y, 0)) for y, v in d.items()} for i, d in made.items()}
    out["oil_products"] = {"use": use, "output": made} | trade
    out["oil"] |= {flow: eu["oil", flow] for flow in ("imports", "exports")}
    return out


def folded(table):
    for owner, kids in FOLD.items():
        for y in list(table["use"].get(owner, {})):
            v = {f: [table[f].get(i, {}).get(y, 0) for i in (owner, *kids)] for f in table}
            if not any(x for f in table for x in v[f][1:]): continue
            inner = min(v["exports"][0], sum(v["imports"][1:])) if "exports" in table else 0
            for f in table: table[f].setdefault(owner, {})[y] = sum(v[f]) - (inner if f in ("imports", "exports") else 0)
    return table


def record(table, start, iso, derived):
    flows = [f for f in FLOWS.values() if not derived or f in ("use", "output")]
    seen = [set(table[f].get(iso, {})) for f in flows if not (derived and f == "output")]
    years = {y: 1 for y in set.intersection(*seen)}
    _, y = BE.look(years, start)
    if y is None: return None, None
    v = {f: table[f].get(iso, {}).get(y, 0) for f in flows}
    if derived: v |= {"imports": max(0, v["use"] - v["output"]), "exports": max(0, v["output"] - v["use"])}
    return {f: round(v[f], 3) for f in ("use", "output", "imports", "exports")}, y


def build():
    fetch()
    all_, rock, starts, marks = tables(), BE.shale(), {}, {}
    for start in STARTS:
        gone, rows = set(absent(start)), {}
        for iso in BE.states(start):
            if iso in gone: continue
            asked = BE.KEPT["former"].get(str(start), {}).get(iso, iso)
            row = {}
            for good in ORDER:
                named = AGENCY if good in ("natural_gas", "coal", "electricity", "oil") else UNION
                derived = False
                if good == "oil":
                    got, y = record(all_[good], start, asked, False)
                    if got: named = f"{AGENCY} for use and output, {UNION} for trade"
                    else: (got, y), derived = record(all_[good], start, asked, True), True
                else: got, y = record(all_[good], start, asked, False)
                if not got or not any(got.values()) and good != "natural_gas": continue
                row[good] = got | {"year": y}
                if good == "coal" and asked in rock: named += ", with oil shale from " + UNION + ", burnt where it is dug"
                words, kind = BE.word(named + f", {asked}" * (asked != iso), start, y)
                if derived: words, kind = words + ", trade as use less output, so only the net of it", "estimate"
                marks.setdefault(kind, {}).setdefault(words, []).append(f"starts.{start}.{iso}.{good}")
            if row: rows[iso] = row
        starts[str(start)] = rows
    return starts, {k: {", ".join(p): w for w, p in sorted(v.items())} for k, v in marks.items()}


def main():
    starts, marks = build()
    head = {"unit": "TWh a year, net heat for fuels"}
    body = ",\n".join(f'"{y}": {{\n' + ",\n".join(f"{json.dumps(i)}: {json.dumps(r)}" for i, r in rows.items()) + "\n}" for y, rows in starts.items())
    FILE.write_text("{\n" + json.dumps(head)[1:-1] + ',\n"starts": {\n' + body + '\n},\n"sources": ' + json.dumps(marks) + "\n}\n")
    for y, rows in starts.items(): print(y, len(rows), "states", {g: sum(g in r for r in rows.values()) for g in ORDER}, {g: round(sum(r[g]["use"] for r in rows.values() if g in r)) for g in ORDER})


if __name__ == "__main__": main()
