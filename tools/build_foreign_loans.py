import json, pathlib, subprocess, sys, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/loans"
STARTS = {2000: 1999, 2008: 2007, 2014: 2013, 2022: 2021, 2027: 2025}
EDITIONS = ["202004", "201604", "201204", "200904", "200604", "200204"]
OWN = {"USD", "EUR", "GBP", "JPY", "CHF", "CNY", "CAD", "AUD", "SEK", "NOK", "DKK", "SGD", "KRW"}
PRIVATE, LONG, DUE = "DT.DOD.DPNG.CD", "DT.DOD.DLXF.CD", ["DT.AMT.DPNG.CD", "DT.INT.DPNG.CD"]
LATE = ["DT.AXA.DLXF.CD", "DT.IXA.DLXF.CD"]
PAID = ["DT.TDS.DECT.CD", "DT.TDS.DPPG.CD"]
LOANS, FOREIGN, ALL = "DT.DOD.DLTL.CD.OT.AR.US", "DT.DOD.DECT.CD.FC.US", "DT.DOD.DECT.CD.AR.US"
BANKS = "Q.5B0.5B0.C.5A.BKL.LDPT.1.ALL.NV.TO1.NBK"


def ask(name, path):
    file = RAW / f"{name}.json"
    if not file.exists():
        file.parent.mkdir(parents=True, exist_ok=True)
        text = subprocess.run(["curl", "-sS", "-A", "curl", f"https://api.worldbank.org/v2/sources/{path}/data?format=json&per_page=30000"], check=True, capture_output=True, text=True).stdout
        file.write_text(text if text.startswith("{") else "{}")
        time.sleep(1)
    source = json.loads(file.read_text()).get("source")
    if not source: return {}
    source = source[0] if isinstance(source, list) else source
    out = {}
    for x in source["data"]:
        if x["value"] is None: continue
        at = {v["concept"]: v["id"] for v in x["variable"]}
        out.setdefault(at["Country"], {})[at["Time"][2:]] = x["value"] / 1e6
    return out


def debts(series): return ask(f"ids-{series}", f"6/country/all/counterpart-area/WLD/series/{series}/time/all")
def old(series, edition): return ask(f"old-{edition}-{series}", f"57/country/all/series/{series}/time/all/version/{edition}")
def quarter(source, series, year): return {c: t[f"{year}Q4"] for c, t in ask(f"q{source}-{year}-{series}", f"{source}/country/all/series/{series}/time/YR{year}Q4").items()}
def last(t, year): return max((y for y in t if int(y) <= year), default=None)


def coins(start):
    file = ROOT / f"data/scenarios/{start}/countries.json"
    codes = {c["iso3"]: c["currency"]["code"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    if file.exists(): codes.update((c, v["currency"]["code"]) for c, v in json.loads(file.read_text()).items() if v and "currency" in v)
    return codes


now = debts(PRIVATE)
long = debts(LONG)
late = [debts(s) for s in LATE]
before = {e: old(PRIVATE, e) for e in EDITIONS}
owed = {q: {y: quarter(22, q, y) for y in STARTS.values() if y > 2000} for q in (LOANS, FOREIGN, ALL)}
banks = {y: quarter(54, BANKS, y) for y in STARTS.values()}
due, paid = [old(s, "201903") for s in DUE], [old(s, "202004") for s in PAID]
part = {}
for y in owed[LOANS]:
    for c, v in owed[FOREIGN][y].items():
        if v > 0 and owed[ALL][y].get(c, 0) > 0: part.setdefault(c, {})[y] = min(v / owed[ALL][y][c], 1.0)

starts, unpaid, count = {}, {}, {}
for start, year in STARTS.items():
    rows, stuck = {}, {}
    for c, money in sorted(coins(start).items()):
        found, euro = None, money == "EUR"
        if not euro and c in now and last(now[c], year) and int(last(now[c], year)) >= year - 2: y = last(now[c], year); found = [now[c][y], "debt", int(y)]
        if not euro and not found:
            for e in EDITIONS:
                t = before[e].get(c, {})
                y = last(t, year)
                if y and (int(y) >= year - 2 or c not in long and c not in owed[LOANS].get(year, {}) and int(y) >= 2015): found = [t[y], "debt_old", int(y)]; break
        if not euro and not found and c in long: found = [0.0, "none", year]
        if not found and owed[LOANS].get(year, {}).get(c, 0) > 0:
            share = part.get(c)
            if share: found = [owed[LOANS][year][c] * share[min(share, key=lambda y: abs(y - year))], "position", year]
            else: found = [0.0, "own_money", year] if money in OWN else [owed[LOANS][year][c], "position_whole", year]
        if not found and money in OWN: found = [0.0, "own_money", year]
        if not found and c in banks[year]: found = [banks[year][c], "banks", year]
        if not found: found = [0.0, "none", year]
        rows[c] = [round(found[0], 1), *found[1:]]
        count.setdefault(start, {}).setdefault(found[1], []).append(c)
        y = last(long.get(c, {}), year)
        if y and long[c][y] > 0: k = sum(t.get(c, {}).get(y, 0.0) for t in late) / long[c][y]
        elif c not in long and rows[c][1] == "debt_old" and rows[c][2] >= 2018:
            y = str(rows[c][2])
            k = 1 - max(paid[0][c][y] - paid[1][c][y], 0.0) / sum(t[c][y] for t in due)
            print(f"{c} {y}: due {sum(t[c][y] for t in due):.0f} m USD, paid at most {paid[0][c][y] - paid[1][c][y]:.0f}, unpaid {k:.3f}")
        else: k = 0.0
        if k >= 0.005: stuck[c] = round(min(k, 1.0), 3)
    starts[start], unpaid[start] = rows, stuck
for s, kinds in count.items(): print(s, {k: len(v) for k, v in kinds.items()}, "banks:", " ".join(kinds.get("banks", [])))
WORDS = {
    "debt": ("read", "long-term debt of private debtors without a public guarantee, International Debt Statistics"),
    "debt_old": ("read", "the same from an older edition, for states the present one leaves out"),
    "position": ("read", "long-term loans of sectors other than state, central bank and banks, times the share of foreign currency in all external debt, Quarterly External Debt Statistics"),
    "position_whole": ("estimate", "the same loans, all taken as foreign currency because the state reports no currencies"),
    "banks": ("estimate", "loans of foreign banks to all who are not banks, the state among them, Joint External Debt Hub"),
    "own_money": ("estimate", "the state borrows abroad in its own money and reports no other"),
    "none": ("estimate", "no private debt in the statistics, taken as nought"),
}
marks = {"read": {}, "estimate": {}}
for s, rows in starts.items():
    for c, r in rows.items(): kind, text = WORDS[r[1]]; marks[kind][f"starts.{s}.{c}"] = text
for s, stuck in unpaid.items(): marks["estimate"][f"unpaid.{s}"] = "arrears of principal and interest in all long-term debt of the state, taken to hold for its private debtors too"
for s in unpaid: marks["read"][f"unpaid.{s}.VEN"] = "2018: 1 less debt service outside public debt over what fell due on private debt; the least that went unpaid" if "VEN" in unpaid[s] else None
marks["read"] = {k: v for k, v in marks["read"].items() if v}
out = ['{\n"starts": {']
out.append(",\n".join(f'"{s}": {{\n' + ",\n".join(f' "{c}": {json.dumps(r)}' for c, r in rows.items()) + "\n}" for s, rows in starts.items()))
out.append('},\n"unpaid": {\n' + ",\n".join(f' "{s}": {json.dumps(v)}' for s, v in unpaid.items()) + "\n},")
out.append('"sources": {\n' + ",\n".join(f' "{k}": {{\n' + ",\n".join(f'  "{p}": {json.dumps(t)}' for p, t in v.items()) + "\n }" for k, v in marks.items()) + "\n}\n}\n")
(ROOT / "data/economy/foreign_loans.json").write_text("\n".join(out))
