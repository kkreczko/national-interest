import json
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data/politics/yields.json"
YEAR = 2027
SURE = 3.0
SHARE = 0.9


def read(name):
    rows = [json.loads(line) for line in open(name) if line.strip()]
    return rows, {(r["iso"], r["policy"]): r["gain"] * (1 if r["moved"] > 0 else -1) for r in rows}


def middle(x):
    return statistics.median(abs(v - statistics.median(x)) for v in x)


def ends(gain, wide, band):
    return min(gain - wide, band[1]), max(gain + wide, band[0])


def main():
    rows, gains = read(sys.argv[1])
    again = read(sys.argv[2])[1]
    states = sorted({r["iso"] for r in rows})
    moved, quiet = [], []
    for p in json.load(open(ROOT / "data/policies.json")):
        x = [gains[s, p["id"]] for s in states]
        sure = abs(statistics.median(x)) > SURE * 1.2533 * 1.4826 * middle(x) / len(x) ** 0.5
        (moved if sure else quiet).append(p["id"])
    edge = round((1 - SHARE) / 2 * (len(states) - 1))
    band, noise = {}, {}
    for p in moved:
        x = sorted(gains[s, p] for s in states)
        band[p] = (x[edge], x[-1 - edge])
    for s in states:
        still = [gains[s, p] for p in quiet]
        gaps = sorted(abs(a - b) for i, a in enumerate(still) for b in still[:i])
        noise[s] = gaps[int(SHARE * len(gaps))]
    pairs = [(s, p) for s, p in again if p in band]

    def inside(times):
        held = 0
        for s, p in pairs:
            low, high = ends(gains[s, p], times * noise[s], band[p])
            held += low <= again[s, p] <= high
        return held / len(pairs)

    times = next(k / 100 for k in range(1000) if inside(k / 100) >= SHARE)
    table = {}
    for s in states:
        x = [ends(gains[s, p], times * noise[s], band[p]) for p in moved]
        table[s] = {"noise": round(noise[s], 6), "low": [round(a, 5) for a, _ in x], "high": [round(b, 5) for _, b in x]}
    others = {"noise": round(statistics.median(noise.values()), 6), "low": [round(band[p][0], 5) for p in moved], "high": [round(band[p][1], 5) for p in moved]}
    marks = {
        "year": "the first year of a new game, in which the runs begin",
        "step": "the part of its range each policy was moved by",
        "months": "the length of the run",
        "states": "crates/ni-server/examples/levers.rs, seed 7: low and high hold the change of the balance summed over the months, in shares of output, from one step up, against a world left alone; noise is the gap that nine of ten pairs of moves of the quiet policies stay under",
        "times": "the width on each side of the measured gain, in units of noise, fitted on seed 8 so that nine of ten repeated measures fall between low and high",
        "others": "for a state that was not measured: the ends between which nine of ten measured states lie, and the middle of their noise",
    }
    lines = ",\n".join(f'  "{s}": {json.dumps(v)}' for s, v in table.items())
    head = json.dumps({"year": YEAR, "months": rows[0]["months"], "step": 0.1, "times": times, "policies": moved, "quiet": quiet, "others": others})[1:-1]
    OUT.write_text("{\n " + head + ',\n "states": {\n' + lines + '\n },\n "sources": ' + json.dumps({"fitted": marks}) + "\n}\n")
    json.load(open(OUT))
    print(f"{len(moved)} policies move the budget, {len(quiet)} do not, {len(states)} states, width {times} of noise, inside {inside(times):.3f}")


if __name__ == "__main__":
    main()
