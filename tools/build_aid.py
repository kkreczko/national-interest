import json, re, sys, zipfile
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
RAW = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/aid"
OUT = ROOT / "data/economy/aid.json"
KNOWN = {c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
YEARS = {2000: 1999, 2008: 2007, 2014: 2013, 2022: 2021, 2027: 2023}
RENT = {"AGO", "ARE", "AZE", "BHR", "BRN", "BTN", "BWA", "COG", "DZA", "GAB", "GNQ", "IRN", "IRQ", "KAZ", "KIR", "KWT", "LBY", "NGA", "NRU", "OMN", "QAT", "SAU", "TCD", "TKM", "TLS", "TUV", "VEN", "YEM"}


def series(name, unit=1.0):
    rows = json.loads((RAW / f"d_{name}.json").read_text())[1]
    return {(r["countryiso3code"], int(r["date"])): r["value"] / unit for r in rows if r["value"] is not None and r["countryiso3code"] in KNOWN}


def thresholds():
    book = zipfile.ZipFile(RAW / "OGHIST.xlsx")
    texts = [re.sub("<[^>]+>", "", t).replace("&gt;", ">") for t in re.findall(r"<si>(.*?)</si>", book.read("xl/sharedStrings.xml").decode(), re.S)]
    for name in sorted(n for n in book.namelist() if n.startswith("xl/worksheets/sheet")):
        cells = {}
        for ref, kind, value in re.findall(r'<c r="([A-Z]+[0-9]+)"([^>]*)>(?:<f[^>]*>.*?</f>|<f[^>]*/>)?<v>(.*?)</v>', book.read(name).decode(), re.S):
            cells[re.match("([A-Z]+)([0-9]+)", ref).groups()] = texts[int(value)] if 't="s"' in kind else value
        for row in sorted({r for _, r in cells}, key=int):
            if not any(cells.get((c, row), "").strip().startswith("High income") for c in "AB"): continue
            for head in map(str, range(1, 12)):
                found = {int(float(cells[c, head])): float(re.sub("[^0-9]", "", v)) for (c, r), v in cells.items() if r == row and re.fullmatch(r">\s*[0-9,]+", v.strip()) and re.fullmatch(r"(19|20)\d\d(\.0)?", cells.get((c, head), ""))}
                if all(y in found for y in YEARS.values()): return found
    raise SystemExit("no line of high income in OGHIST.xlsx")


def budget():
    grants, output, aid, usd = (series(n) for n in ("GC.REV.GOTR.CN", "NY.GDP.MKTP.CN", "DT.ODA.ALLD.CD", "NY.GDP.MKTP.CD"))
    rows = {}
    for k in grants:
        if k in output and k in aid and k in usd and grants[k] <= output[k] and k[0] not in RENT: rows.setdefault(k[0], []).append((aid[k] / usd[k], grants[k] / output[k]))
    rows = [np.array(v) - np.mean(v, 0) for v in rows.values() if len(v) >= 5]
    slope = lambda pick: sum((r[:, 0] * r[:, 1]).sum() for r in pick) / sum((r[:, 0] ** 2).sum() for r in pick)
    rng = np.random.default_rng(1)
    wide = np.std([slope([rows[k] for k in rng.integers(0, len(rows), len(rows))]) for _ in range(400)])
    return slope(rows), wide, sum(map(len, rows)), len(rows)


def record(year, given, got, sent):
    total = {i: max(v, 0.0) for (i, y), v in got.items() if y == year}
    to = {d: {i: v for (i, y), v in t.items() if y == year and v > 0 and total.get(i, 0) > 0} for d, t in sent.items()}
    direct = {i: sum(t.get(i, 0.0) for t in to.values()) for i in total}
    to = {d: {i: v * min(1.0, total[i] / direct[i]) for i, v in t.items()} for d, t in to.items()}
    common = {i: max(total[i] - direct[i], 0.0) for i in total}
    left = {d: max(given.get((d, year), 0.0) - sum(t.values()), 0.0) for d, t in to.items()}
    scale = sum(common.values()) / sum(left.values())
    assert scale <= 1.0, (year, scale)
    cut = lambda t: {i: round(v, 2) for i, v in sorted(t.items()) if v >= 0.005}
    rows = {d: {"common": round(left[d] * scale, 2), "to": cut(t)} for d, t in to.items() if left[d] + sum(t.values()) > 0}
    paid = sum(v["common"] + sum(v["to"].values()) for v in rows.values())
    print(year, "received", round(sum(total.values())), "paid", round(paid), "common", round(sum(common.values())), "part of what donors gave beyond named states", round(scale, 3))
    return {"common": cut(common), "from": rows}


def main():
    given, got = series("DC.ODA.TOTL.CD", 1e6), series("DT.ODA.ALLD.CD", 1e6)
    sent = {d: series(f"DC.DAC.{d}L.CD", 1e6) if (RAW / f"d_DC.DAC.{d}L.CD.json").exists() else {} for d in sorted({i for i, _ in given})}
    line, (share, wide, rows, states) = thresholds(), budget()
    print("part that goes through the budget", share, wide, rows, states)
    starts = {str(s): {"year": y, "rich": round(line[y] / 1000, 3), **record(y, given, got, sent)} for s, y in YEARS.items()}
    sources = {
        "read": {
            "starts": "World Bank, World Development Indicators, $ million in the year before the start: from.to is DC.DAC.<donor>L.CD, common of a receiver the rest of its DT.ODA.ALLD.CD (organisations, institutions of the European Union, donors without a series), common of a donor its part of that sum by what is left of its DC.ODA.TOTL.CD",
            "starts.rich": "World Bank, history of the income groups (OGHIST): the line of high income for that year, $ thousand a head",
        },
        "fitted": {"budget": f"part of a change in aid that shows in grants and other revenue of the state, standard error {wide:.3f}: {rows} years of {states} states without large rents, 1999-2023, each against its own mean, World Bank GC.REV.GOTR.CN and DT.ODA.ALLD.CD"},
        "estimate": {"starts.2027": "the record of 2023, the latest there is, carried forward"},
    }
    return {"budget": round(float(share), 2), "starts": starts, "sources": sources}


if __name__ == "__main__":
    book = main()
    rows = ",\n".join(f'  "{k}": {json.dumps(v, separators=(",", ":"))}' for k, v in book["starts"].items())
    marks = json.dumps(book["sources"], indent=1, ensure_ascii=False).replace("\n", "\n ")
    OUT.write_text(f'{{\n "budget": {book["budget"]},\n "starts": {{\n{rows}\n }},\n "sources": {marks}\n}}\n')
