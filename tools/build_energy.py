import csv, json, subprocess, sys, zipfile

from build_accounts import STARTS, WORLD, place
from country_common import MIXK, RAW, ROOT, absent, parts

HERE, FILE = RAW / "energy", ROOT / "data/world/energy.json"
JOBS = {"INTL.zip": "https://www.eia.gov/opendata/bulk/INTL.zip",
        "ember.csv": "https://files.ember-energy.org/public-downloads/generation/outputs/release_generation_yearly_global.csv",
        "shale.json": "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/nrg_bal_c?format=JSON&lang=EN&nrg_bal=PPRD&siec=S2000&unit=GWH"}
KEPT = json.loads(FILE.read_text())
RULES = KEPT["rules"]
FUELS = ("crude_oil_twh", "natural_gas_twh", "coal_twh")
GOODS = {"crude_oil": "crude_oil_twh", "natural_gas": "natural_gas_twh", "coal": "coal_twh"}
EIA = {"crude": "57-1-TBPD", "liquids": "58-1-TBPD", "gas": "26-1-TJ", "heat": "7-1-TJ", "mined": "7-1-MT", "lignite_heat": "14-1-TJ", "lignite": "14-1-MT", "total": "2-12-BKWH",
       "nuclear": "27-12-BKWH", "hydro": "33-12-BKWH", "wind": "37-12-BKWH", "solar": "116-12-BKWH", "bio": "38-12-BKWH", "earth": "35-12-BKWH", "coal": "30-12-BKWH", "gas_fired": "31-12-BKWH", "oil": "32-12-BKWH"}
EMBER = {"coal": ["Coal"], "gas": ["Gas"], "oil": ["Other fossil"], "nuclear": ["Nuclear"], "hydro": ["Hydro"], "wind": ["Wind"], "solar": ["Solar"], "other": ["Bioenergy", "Other renewables"]}
AGENCY = {"coal": ["coal"], "gas": ["gas_fired"], "oil": ["oil"], "nuclear": ["nuclear"], "hydro": ["hydro"], "wind": ["wind"], "solar": ["solar"], "other": ["bio", "earth"]}
LOAD = {"coal": .5, "gas": .4, "oil": .3, "nuclear": .82, "hydro": .4, "wind": .27, "solar": .14, "other": .55}
CODES = {"XKS": "KOS", "XKX": "KOS"}


def fetch():
    HERE.mkdir(parents=True, exist_ok=True)
    for name, url in JOBS.items():
        if not (HERE / name).exists(): subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "300", "-o", str(HERE / name), url], check=True)


def agency():
    names, out = {v: k for k, v in EIA.items()}, {k: {} for k in EIA}
    z = zipfile.ZipFile(HERE / "INTL.zip")
    for line in z.open(z.namelist()[0]):
        if b'.A"' not in line[:60]: continue
        j = json.loads(line)
        a = j.get("series_id", "..").split(".")[1].split("-")
        key = names.get("-".join((*a[:2], a[-1]))) if len(a) == 4 else None
        if key: out[key][CODES.get(a[2], a[2])] = {int(y): float(v) for y, v in j["data"] if isinstance(v, (int, float))}
    return out


def ember():
    out = {}
    for r in csv.DictReader(open(HERE / "ember.csv")):
        if r["ISO 3 code"] and r["Generation (TWh)"]: out.setdefault(CODES.get(r["ISO 3 code"], r["ISO 3 code"]), {}).setdefault(int(r["Year"]), {})[r["Electricity source"]] = float(r["Generation (TWh)"])
    return out


def shale():
    j = json.loads((HERE / "shale.json").read_text())
    places, times = (list(j["dimension"][k]["category"]["index"]) for k in ("geo", "time"))
    codes, out = {c["iso2"]: c["iso3"] for c in json.loads(WORLD.read_text())}, {}
    for k, v in j["value"].items():
        g, t = divmod(int(k), len(times))
        if places[g] in codes and v: out.setdefault(codes[places[g]], {})[int(times[t])] = v / 1000
    return out


def heated(eia, iso):
    heat, mined = eia["heat"].get(iso, {}), eia["mined"].get(iso, {})
    brown, weight, out, kept = eia["lignite_heat"].get(iso, {}), eia["lignite"].get(iso, {}), {}, None
    for y in sorted(heat):
        v = heat[y]
        if weight.get(y) and brown.get(y):
            grade = brown[y] / weight[y]
            if kept and abs(grade / kept - 1) > RULES["jump"]: v += weight[y] * (kept - grade)
            else: kept = grade
        out[y] = v * RULES["net"]["coal"] / 3600
    return out


def fuels(eia, rock):
    oil, barrel = {}, 365 * RULES["tonne"] * RULES["toe"] / 1000
    for i, d in eia["crude"].items(): oil[i] = {y: (v + RULES["liquids"] * eia["liquids"].get(i, {}).get(y, 0)) * barrel for y, v in d.items()}
    gas = {i: {y: v * RULES["net"]["gas"] / 3600 for y, v in d.items()} for i, d in eia["gas"].items()}
    coal = {i: heated(eia, i) for i in eia["heat"]}
    for i, d in rock.items():
        for y, v in d.items():
            if not coal.get(i, {}).get(y): coal.setdefault(i, {})[y] = v
    return dict(zip(FUELS, (oil, gas, coal)))


def look(d, start):
    order = range(RULES["last"], RULES["last"] - 7, -1) if start == STARTS[-1] else [start + s for s in RULES["order"]]
    return next(((d[y], y) for y in order if y in d), (None, None))


def word(source, start, year): return f"{source}, {year}", "read" if year in (start - 1, start, RULES["last"]) else "estimate"


def dug(table, start, iso):
    split = KEPT["split"].get(str(start), {}).get(iso)
    if split:
        v, y = look(table.get(split["of"], {}), start)
        return (v or 0) * split["share"], f"US Energy Information Administration, {y}, for {split['of']} before 2011, divided under split", "estimate"
    old = KEPT["former"].get(str(start), {}).get(iso)
    v, y = look(table.get(old or iso, {}), start)
    if v is None: return 0, "the agency counts nothing", "read"
    return v, *word("Eurostat, nrg_bal_c, oil shale" if iso in KEPT["shale"] and table is KEPT["coal"] else "US Energy Information Administration" + f", {old}" * bool(old), start, y)


def power(eia, green, start, iso):
    union = [iso, *(parts(start, iso) if start == STARTS[0] and iso in KEPT["former"].get(str(start), {}) else [])]
    if iso not in KEPT["aside"]:
        d, y = look(green.get(iso, {}), start)
        if d:
            rows = [green[i][y] for i in union if y in green.get(i, {})]
            return {k: sum(r.get(s, 0) for r in rows for s in names) for k, names in EMBER.items()}, *word("Ember", start, y)
    total, y = look(eia["total"].get(iso, {}), start)
    if total: return {k: sum(eia[s].get(iso, {}).get(y, 0) for s in names) for k, names in AGENCY.items()}, *word("US Energy Information Administration", start, y)
    return None, None, None


def share(v):
    s = sum(v.values()) or 1
    mix = {k: round(v[k] / s, 4) for k in MIXK}
    top = max(mix, key=mix.get)
    return mix | {top: round(mix[top] + 1 - sum(mix.values()), 4)}


def states(start):
    base = {c["iso3"]: c["ind"] for c in json.loads(WORLD.read_text())}
    if start == STARTS[-1]: return base
    return {i: v["ind"] for i, v in json.loads((ROOT / f"data/scenarios/{start}/countries.json").read_text()).items() if v}


def wealth(ind): return ind["gdp_pc_ppp"] * ind["population"]


def build():
    fetch()
    eia, green, rock = agency(), ember(), shale()
    tables = fuels(eia, rock)
    KEPT["shale"], KEPT["coal"] = set(rock), tables["coal_twh"]
    rows, marks, home = {}, {}, states(STARTS[-1])
    for start in (STARTS[-1], *STARTS[:-1]):
        here, out = states(start), {}
        for iso in here:
            if iso in absent(start): continue
            row = {}
            for f in FUELS:
                v, words, kind = dug(tables[f], start, iso)
                row[f] = round(max(0, v), 3)
                if row[f]: marks.setdefault((kind, words), []).append(f"starts.{start}.{iso}.{f}")
            v, words, kind = power(eia, green, start, iso)
            hand = KEPT["given"].get(iso)
            if v:
                for gone, into in (KEPT["closed"].get(iso, {}) if start == STARTS[-1] else {}).items(): v[into], v[gone] = v[into] + v[gone], 0
                total, mix = sum(v.values()), share(v)
            else:
                known = hand or rows[STARTS[-1]][iso]
                total = known["electricity_twh"] * (min(1, (wealth(here[iso]) / wealth(home[iso])) ** RULES["bend"]) if start != STARTS[-1] else 1)
                mix, words, kind = share({k: known["mix"].get(k, 0) for k in MIXK}), "written by hand under given, in earlier starts less by output" if hand else "the 2027 start, less by output", "estimate"
            out[iso] = row | {"electricity_twh": round(total, 3), "mix": mix}
            marks.setdefault((kind, words), []).extend(f"starts.{start}.{iso}.{f}" for f in ("electricity_twh", "mix"))
        rows[start] = out
    del KEPT["shale"], KEPT["coal"]
    return rows, marks


def ship(rows, rough):
    base = {}
    for start in (STARTS[-1], *STARTS[:-1]):
        path = WORLD if start == STARTS[-1] else ROOT / f"data/scenarios/{start}/countries.json"
        whole = {g: sum(r[f] for r in rows[start].values()) for g, f in GOODS.items()}
        text = path.read_text().split("\n")
        for n, line in enumerate(text):
            body, tail = line.removesuffix(","), "," * line.endswith(",")
            if body[:1] not in ("{", '"') or len(body) < 2: continue
            full = body[0] == "{"
            row = json.loads(body if full else "{" + body + "}")
            iso, state = (row["iso3"], row) if full else next(iter(row.items()))
            if state is None: continue
            made = rows[start][iso]
            state["production"] = made
            found = {g: float(f"{made[f] / whole[g]:.5g}") for g, f in GOODS.items() if made[f] / whole[g] > 1e-6}
            state["minerals"] = dict(sorted(({g: v for g, v in state["minerals"].items() if g not in GOODS} | found).items()))
            marks = state["estimated"] if "estimated" in state else base[iso]
            marks = sorted({m for m in marks if m != "production"} | ({"production"} if (start, iso) in rough else set()))
            if full: base[iso] = marks; state["estimated"] = marks
            elif marks != base[iso] or "estimated" in state: place(state, marks, base[iso])
            out = json.dumps(row, ensure_ascii=False)
            text[n] = (out if full else out[1:-1]) + tail
        path.write_text("\n".join(text))


def divide(total, w):
    s = sum(w)
    exact = [total * x / s for x in w]
    out = [int(x) for x in exact]
    for k in sorted(range(len(w)), key=lambda k: out[k] - exact[k])[:total - sum(out)]: out[k] += 1
    return out


def place_by_region(made):
    path = ROOT / "data/world/regions.json"
    rows = json.loads(path.read_text())
    held, states = {}, {c["iso3"]: c for c in json.loads(WORLD.read_text())}
    for r in rows: held.setdefault(r["iso3"], []).append(r)
    for iso, regions in held.items():
        for good in GOODS:
            has, site = good in states[iso]["minerals"], KEPT["sites"].get(iso, {}).get(good)
            known = any(r["minerals"].get(good) for r in regions)
            for r in regions:
                if not has: r["minerals"].pop(good, None)
                elif not known and r["id"] == (site or max(regions, key=lambda r: r["area_km2"])["id"]): r["minerals"][good] = 1.0
        for fuel, part in made[iso]["mix"].items():
            total = round(made[iso]["electricity_twh"] * part * 1e6 / 8760 / LOAD[fuel])
            w = [r["plants_mw"][fuel] for r in regions]
            for r, x in zip(regions, divide(total, w if sum(w) else [r["population"] for r in regions])): r["plants_mw"][fuel] = x
    path.write_text("[\n" + ",\n".join(json.dumps(r, ensure_ascii=False) for r in rows) + "\n]\n")
    now = {r["id"]: r["plants_mw"] for r in rows}
    for start in STARTS[:-1]:
        path = ROOT / f"data/scenarios/{start}/regions.json"
        text = path.read_text().split("\n")
        for n, line in enumerate(text):
            if '"plants_mw"' not in line: continue
            tail = "," * line.endswith(",")
            row = json.loads("{" + line.removesuffix(",") + "}")
            for i, v in row.items(): v["plants_mw"] = now[i] | {"nuclear": v["plants_mw"]["nuclear"]}
            text[n] = json.dumps(row, ensure_ascii=False)[1:-1] + tail
        path.write_text("\n".join(text))


def main():
    rows, marks = build()
    KEPT["starts"] = {str(s): rows[s] for s in STARTS}
    for d in KEPT["sources"].values():
        for p in [p for p in d if p.startswith("starts.")]: del d[p]
    for (kind, words), paths in sorted(marks.items()): KEPT["sources"].setdefault(kind, {})[", ".join(paths)] = words
    FILE.write_text(json.dumps(KEPT, ensure_ascii=False))
    rough = {(int(p.split(".")[1]), p.split(".")[2]) for p in ", ".join(p for p in KEPT["sources"]["estimate"] if p.startswith("starts.")).split(", ") if p} | {(STARTS[-1], i) for i in KEPT["war"]}
    print({s: (len(r), sum((s, i) in rough for i in r)) for s, r in rows.items()})
    if "--ship" in sys.argv:
        ship(rows, rough)
        place_by_region(rows[STARTS[-1]])


if __name__ == "__main__": main()
