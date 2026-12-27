import argparse, csv, json, pathlib, re, statistics, zipfile
from xml.etree import ElementTree

from build_defence import BOOK, NAMES, ROOT, WORLD

M = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
YEARS = {2000: (1999, 2000), 2008: (2007, 2008), 2014: (2013, 2014), 2022: (2021, 2022), 2027: (2025,)}


def number(v): return float(v) if re.fullmatch(r"-?\d[\d.]*(?:E-?\d+)?", v or "") else None


def sheet(path, name):
    z = zipfile.ZipFile(path)
    words = ["".join(t.text or "" for t in s.iter(M + "t")) for s in ElementTree.fromstring(z.read("xl/sharedStrings.xml"))]
    names = [s.get("name") for s in ElementTree.fromstring(z.read("xl/workbook.xml")).iter(M + "sheet")]
    head, out = None, {}
    for r in ElementTree.fromstring(z.read(f"xl/worksheets/sheet{names.index(name) + 1}.xml")).iter(M + "row"):
        d = {}
        for c in r:
            v = c.find(M + "v")
            if v is not None: d[re.match("[A-Z]+", c.get("r"))[0]] = words[int(v.text)] if c.get("t") == "s" else v.text
        if d.get("A") == "Country": head = d
        elif head and len(d) > 5: out[d["A"].strip()] = {head[k].strip(): v for k, v in d.items() if k in head}
    return out


def theirs(path):
    world = json.loads(WORLD.read_text())
    known = NAMES | {c["name_en"].lower(): c["iso3"] for c in world} | {"united states of america": "USA", "viet nam": "VNM", "congo, dr": "COD"}
    rows = {known.get(k.replace("*", "").strip().lower()): v for k, v in sheet(path, "Share of GDP").items()}
    return {c: {int(y): 100 * number(x) for y, x in v.items() if y.isdigit() and number(x) is not None} for c, v in rows.items() if c}


def main():
    p = argparse.ArgumentParser(description="Defence spending at each start beside SIPRI's; keep both files outside the repository, SIPRI's terms do not allow its tables in it")
    p.add_argument("sipri", type=pathlib.Path, help="SIPRI-Milex-data-1949-2025_v1.2.xlsx from https://www.sipri.org/databases/milex")
    p.add_argument("out", type=pathlib.Path, help="table to write, csv")
    p.add_argument("--part", type=float, default=0.25, help="a difference is large above this part of SIPRI's figure")
    p.add_argument("--points", type=float, default=0.5, help="and above this many points of output")
    a = p.parse_args()
    if a.out.resolve().is_relative_to(ROOT) and not a.out.resolve().is_relative_to(ROOT / "target"): p.error("the table carries SIPRI's figures and may not lie in the repository")
    kept, sipri = json.loads(BOOK.read_text()), theirs(a.sipri)
    marks = {path: (kind, words) for kind, d in kept["sources"].items() for path, words in d.items()}
    with a.out.open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["start", "state", "ours", "mark", "source", "sipri", "ratio", "large"])
        for start, years in YEARS.items():
            ratios, large = [], []
            for c, v in kept["starts"][str(start)].items():
                kind, words = marks[f"starts.{start}.{c}"]
                words = marks.get(f"given.{start}.{c}", (kind, words))[1]
                own = sipri.get(c, {})
                got = [own[y] for y in years if y in own] or ([own[2024]] if start == 2027 and 2024 in own else [])
                s = statistics.mean(got) if got else None
                far = s is not None and abs(100 * v - s) > max(a.part * s, a.points)
                w.writerow([start, c, round(100 * v, 2), kind, words, "" if s is None else round(s, 2), round(100 * v / s, 2) if s else "", "yes" if far else ""])
                if s and kind != "estimate": ratios.append(100 * v / s)
                if far: large.append(f"{c} {100 * v:.1f}/{s:.1f}")
            near = lambda k: sum(abs(x - 1) <= k for x in ratios) / len(ratios)
            print(f"{start}: {len(ratios)} states, median {statistics.median(ratios):.2f}, within a tenth {near(0.1):.0%}, within a quarter {near(0.25):.0%}; large {len(large)}: {' '.join(large)}")


if __name__ == "__main__": main()
