import json, re, subprocess, sys, zipfile
from pathlib import Path

from country_common import ROOT

RAW = (Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw") / "un_accounts"
URL = "https://unstats.un.org/unsd/amaapi/api/file/2"
STARTS = {2000: 2000, 2008: 2008, 2014: 2014, 2022: 2022, 2027: None}
ROWS = {"Mining, Manufacturing, Utilities (ISIC C-E)": "industry", "Manufacturing (ISIC D)": "manufacturing", "Construction (ISIC F)": "building"}
NAMES = {
    "Bolivia (Plurinational State of)": "BOL", "Brunei Darussalam": "BRN", "Cabo Verde": "CPV", "China, People's Republic of": "CHN", "Congo": "COG", "D.P.R. of Korea": "PRK", "D.R. of the Congo": "COD",
    "Czechia": "CZE", "Côte d'Ivoire": "CIV", "Eswatini": "SWZ", "Kingdom of Eswatini": "SWZ", "Gambia": "GMB", "Iran (Islamic Republic of)": "IRN", "Iran, Islamic Republic of": "IRN", "Kosovo": "KOS",
    "Lao People's DR": "LAO", "Micronesia (FS of)": "FSM", "Republic of Korea": "KOR", "Republic of Moldova": "MDA", "Republic of North Macedonia": "MKD", "North Macedonia": "MKD", "Russian Federation": "RUS",
    "Saint Kitts and Nevis": "KNA", "St. Vincent and the Grenadines": "VCT", "State of Palestine": "PSE", "Sudan": "SDN", "South Sudan": "SSD", "Syrian Arab Republic": "SYR", "Türkiye": "TUR", "Turkey": "TUR",
    "U.R. of Tanzania: Mainland": "TZA", "United Republic of Tanzania: Mainland": "TZA", "United Republic of Tanzania": "TZA", "United Kingdom": "GBR", "United States": "USA", "United States of America": "USA",
    "Venezuela (Bolivarian Republic of)": "VEN", "Viet Nam": "VNM", "Netherlands (Kingdom of the)": "NLD", "Netherlands": "NLD",
    "Sao Tome and Principe": "STP", "Sudan (Former)": "SDN", "Timor-Leste": "TLS",
}


def sheet():
    path = RAW / "2.bin"
    if not path.exists():
        RAW.mkdir(parents=True, exist_ok=True)
        subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "120", "-o", str(path), URL], check=True)
    book = zipfile.ZipFile(path)
    unescape = lambda s: s.replace("&amp;", "&").replace("&apos;", "'").replace("’", "'")
    words = [unescape("".join(re.findall(r"<t[^>]*>(.*?)</t>", s, re.S))) for s in re.findall(r"<si>(.*?)</si>", book.read("xl/sharedStrings.xml").decode(), re.S)]
    for row in re.findall(r"<row.*?</row>", book.read("xl/worksheets/sheet1.xml").decode(), re.S):
        out = {}
        for place, kind, value in re.findall(r'<c r="([A-Z]+)\d+"([^>]*)><v>(.*?)</v>', row):
            out[place] = words[int(value)] if 't="s"' in kind else value
        yield out


def main():
    rows = list(sheet())
    head = next(r for r in rows if "CountryID" in r.values())
    years = {int(v): k for k, v in head.items() if v.isdigit()}
    country, label = (next(k for k, v in head.items() if v == name) for name in ("Country", "IndicatorName"))
    found = {}
    for r in rows:
        if r.get(label) in ROWS:
            found.setdefault(r[country], {})[ROWS[r[label]]] = r
    states = {c["name_en"]: c["iso3"] for c in json.loads((ROOT / "data/world/countries.json").read_text())}
    ids = {name: NAMES.get(name) or states.get(name) for name in found}
    out = {}
    last = max(years)
    for start, year in STARTS.items():
        column = years[year or last]
        part = {}
        for name, r in found.items():
            if ids[name] and len(r) == 3 and all(column in v for v in r.values()):
                industry, made, built = (float(r[k][column]) for k in ("industry", "manufacturing", "building"))
                if industry - made + built > 0:
                    part[ids[name]] = round(max(industry - made, 0) / (max(industry - made, 0) + built), 3)
        out[str(start)] = dict(sorted(part.items()))
        print(start, year or last, len(part), "missing", sorted(set(states.values()) - set(part)))
    print("not read", sorted(n for n, i in ids.items() if not i))
    out["sources"] = {"read": {"": f"mining and utilities over mining, utilities and construction, United Nations Statistics Division, National Accounts Main Aggregates, current prices in dollars, the year of the start, {last} for 2027"}}
    (ROOT / "data/economy/digging.json").write_text(json.dumps(out, indent=1).replace(",\n  ", ", ") + "\n")


main()
