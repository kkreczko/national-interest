import json, subprocess

from build_accounts import STARTS, WORLD
from country_common import RAW, ROOT

FILE, HERE = ROOT / "data/world/lng.json", RAW / "lng"
NAME = "ggit-lng_map_2026-10-v2.geojson"
URL = f"https://publicgemdata.nyc3.cdn.digitaloceanspaces.com/Current_maps/ggit-lng/{NAME}"
KEPT = json.loads(FILE.read_text())
BUILT, SIDE = ("operating", "idled", "mothballed", "retired"), {"export": "sells", "import": "lands"}
REGISTER = "Global Energy Monitor, Global Gas Infrastructure Tracker, October 2026"


def fetch():
    HERE.mkdir(parents=True, exist_ok=True)
    if not (HERE / NAME).exists(): subprocess.run(["curl", "-sSfL", "-A", "curl", "-m", "600", "-o", str(HERE / NAME), URL], check=True)


def units():
    codes = {c["name_en"]: c["iso3"] for c in json.loads(WORLD.read_text())} | KEPT["names"]
    seen = set()
    for f in json.loads((HERE / NAME).read_text())["features"]:
        p = f["properties"]
        if p.get("tracker-acro") != "LNG" or p["status"] not in BUILT or not p["capacity"]: continue
        name = f"{p['name']}|{p['unit-name']}"
        seen.add(name)
        yield {"name": name, "iso": codes[p["country-area1"]], "side": SIDE[p["facility-type"]], "size": float(p["capacity"]), "since": KEPT["began"].get(name, int(p["start-year"])), "until": None if p["status"] == "operating" else KEPT["closed"][name]}
    if lost := (set(KEPT["closed"]) | set(KEPT["began"])) - seen: raise SystemExit(f"not in the register: {sorted(lost)}")


def main():
    fetch()
    all_, starts = list(units()), {}
    for start in STARTS:
        rows = {}
        for u in all_:
            if u["since"] < start and (u["until"] is None or u["until"] >= start):
                row = rows.setdefault(u["iso"], {})
                row[u["side"]] = row.get(u["side"], 0) + u["size"] * KEPT["rules"]["heat"]
        starts[str(start)] = {i: {k: round(v, 2) for k, v in sorted(rows[i].items())} for i in sorted(rows)}
    marks = {"physical": {"rules.heat": "net heat of a tonne of methane, 50 MJ a kilogram, in megawatt-hours"},
             "read": {"starts": REGISTER + ": units built before the start and not closed by then, nameplate"},
             "second_hand": {"began": "first year of exports, where the register gives the year of the older terminal for imports", "closed": "last year of work of a unit the register no longer counts as working; the register gives no year. Only whether the unit still worked at a start is read from it"},
             "estimate": {f"closed.{k}": "no source found for the year; the state landed 71 TWh in 2021 (data/world/energy_use.json) and the register counts its next terminal, Al Zour, from 2022, so the floating ones are held to have worked until it took over" for k in KEPT["closed"] if k.startswith("Mina Al-Ahmadi")}}
    head = {"unit": "TWh a year, net heat"} | {k: KEPT[k] for k in ("rules", "names", "began", "closed")}
    body = ",\n".join(f'"{y}": {{\n' + ",\n".join(f"{json.dumps(i)}: {json.dumps(r)}" for i, r in rows.items()) + "\n}" for y, rows in starts.items())
    FILE.write_text("{\n" + json.dumps(head, ensure_ascii=False)[1:-1] + ',\n"starts": {\n' + body + '\n},\n"sources": ' + json.dumps(marks) + "\n}\n")
    for y, rows in starts.items():
        for side in ("sells", "lands"): print(y, side, round(sum(r.get(side, 0) for r in rows.values())), "TWh:", ", ".join(f"{i} {r[side]:.0f}" for i, r in sorted(rows.items(), key=lambda x: -x[1].get(side, 0)) if side in r))


if __name__ == "__main__": main()
