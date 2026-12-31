import csv, json, pathlib, sys, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "data/raw/firm_ages"
LAST = 2023
ADDRESS = f"https://www2.census.gov/programs-surveys/bds/tables/time-series/{LAST}/bds{LAST}_fa_fz.csv"
STARTS = {2000: 2000, 2008: 2008, 2014: 2014, 2022: 2022, 2027: LAST}
AGES = {"a": 0, "b": 1, "c": 2, "d": 3, "e": 4, "f": 5, "g": 6, "h": 11, "i": 16, "j": 21, "k": 26, "l": 26}
SIZES = {"a": 1, "b": 5, "c": 10, "d": 20, "e": 100, "f": 500, "g": 1000, "h": 2500, "i": 5000, "j": 10000}

def rows():
    path = RAW / f"bds{LAST}_fa_fz.csv"
    if not path.exists():
        RAW.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(ADDRESS, timeout=120) as page:
            path.write_bytes(page.read())
    with path.open() as f:
        return list(csv.DictReader(f))

def main():
    ages, sizes, table = sorted(set(AGES.values())), sorted(SIZES.values()), rows()
    out = {}
    for start, year in STARTS.items():
        grid = [[0] * len(ages) for _ in sizes]
        for r in table:
            if int(r["year"]) != year or not r["firms"].isdigit():
                continue
            grid[sizes.index(SIZES[r["fsize"][0]])][ages.index(AGES[r["fage"][0]])] += int(r["firms"])
        out[str(start)] = grid
    words = "US Census Bureau, Business Dynamics Statistics 2023, firms by age and size: number of firms in the United States, a row for each size, a column for each age; the year of the start, 2023 for 2027; cells the bureau withholds are 0; used for every state, for want of a table of the others"
    head = {"sources": {"read": {"firms": words, "ages": "least age of each column, years; the last holds all firms of 26 years and more", "sizes": "least staff of each row, people"}}}
    lines = ",\n".join(f'  "{k}": [\n' + ",\n".join("   " + json.dumps(r) for r in v) + "\n  ]" for k, v in out.items())
    text = json.dumps(head, indent=1)[:-2] + f',\n "ages": {json.dumps(ages)},\n "sizes": {json.dumps(sizes)}' + ',\n "firms": {\n' + lines + "\n }\n}\n"
    json.loads(text)
    (ROOT / "data/economy/firm_ages.json").write_text(text)

main()
