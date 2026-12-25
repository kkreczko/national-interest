import csv, json, math, pathlib, statistics, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / "data/raw/health"

def record(code):
    out = {}
    for r in json.loads((RAW / "wb" / f"{code}.json").read_text())[1] or []:
        if r["countryiso3code"] and r["value"] is not None: out.setdefault(r["countryiso3code"], {})[int(r["date"])] = float(r["value"])
    return out

def lives():
    out = {}
    with open(RAW / "owid/life-expectancy.csv") as f:
        for r in csv.reader(f):
            if len(r) >= 4 and r[1] and r[2].isdigit(): out.setdefault(r[1], {})[int(r[2])] = float(r[3])
    return out

def mean(rows, key, weight="people"): return sum(r[key] * r[weight] for r in rows) / max(sum(r[weight] for r in rows), 1e-9)

def main():
    rows = [{k: (v if k in ("iso", "tier") else float(v)) for k, v in r.items()} for r in csv.DictReader(open(sys.argv[1]))]
    years = sorted({r["year"] for r in rows})
    past, classes, suicide = lives(), {k: record(c) for k, c in (("comm", "SH.DTH.COMM.ZS"), ("ncd", "SH.DTH.NCOM.ZS"), ("injury", "SH.DTH.INJR.ZS"))}, record("SH.STA.SUIC.P5")
    first = {r["iso"]: r for r in rows if r["year"] == years[0]}
    rank = sorted(first, key=lambda i: first[i]["income"])
    band = {iso: ("low", "lower middle", "upper middle", "high")[min(3, 4 * k // len(rank))] for k, iso in enumerate(rank)}
    print("life expectancy, weighted by people: year | model, without epidemics and hunger, record | median error by state, largest errors")
    for y in years:
        now = [r for r in rows if r["year"] == y]
        real = int(y) if y != int(y) else int(y) - 1
        both = [(r, past[r["iso"]][real]) for r in now if real in past.get(r["iso"], {})]
        line = f"{y:.1f} | {mean(now, 'life'):.1f} {mean(now, 'calm'):.1f}"
        if both:
            for r, v in both: r["real"] = v
            worst = sorted(both, key=lambda x: -abs(x[0]["life"] - x[1]))[:6]
            line += f" {mean([r for r, _ in both], 'real'):.1f} | {statistics.median(abs(r['life'] - v) for r, v in both):.1f}; " + ", ".join(f"{r['iso']} {r['life'] - v:+.1f}" for r, v in worst)
        print(line)
    for name in ("low", "lower middle", "upper middle", "high"):
        path = []
        for y in years:
            now = [r for r in rows if r["year"] == y and band.get(r["iso"]) == name]
            real = [r for r in now if "real" in r]
            path.append(f"{mean(now, 'life'):.1f}" + (f"/{mean(real, 'real'):.1f}" if real else ""))
        print(f"  {name}: " + " ".join(path))
    causes = ["heart", "cancer", "metabolic", "lungs", "infections", "mind", "addiction", "injury", "other"]
    for y in (years[0], years[-1]):
        print(f"deaths per 100k by cause, {y:.1f}: " + " ".join(causes))
        for name in ("low", "lower middle", "upper middle", "high"):
            now = [r for r in rows if r["year"] == y and band.get(r["iso"]) == name]
            people = sum(r["people"] for r in now)
            dead = [sum(r[c] for r in now) for c in causes]
            total = sum(dead)
            shares = [dead[4] / total, dead[7] / total]
            real = [mean([dict(r, v=classes[k][r["iso"]][max(t for t in classes[k][r["iso"]] if t <= max(y, 2000))]) for r in now if classes[k].get(r["iso"])], "v") for k in ("comm", "injury")]
            print(f"  {name:13}" + " ".join(f"{d / people * 1e5:7.1f}" for d in dead) + f" | infections {shares[0]:.2f} (record {real[0] / 100:.2f}), injuries {shares[1]:.2f} (record {real[1] / 100:.2f})")
    for y in (years[0], years[len(years) // 2], years[-1]):
        now = [r for r in rows if r["year"] == y]
        print(f"{y:.1f}: suicides {sum(r['suicides'] for r in now) / sum(r['people'] for r in now) * 1e5:.1f} per 100k, depression {mean(now, 'mind'):.3f}, undernourished {mean(now, 'lacking'):.3f}, care {mean(now, 'care'):.2f}, smoke {mean(now, 'smoke'):.2f}, drink {mean(now, 'drink'):.2f}, weight {mean(now, 'weight'):.2f}, air {mean(now, 'air'):.2f}, poverty {mean(now, 'poverty'):.2f}, knowledge {mean(now, 'knowledge'):.2f}, addiction {mean(now, 'addiction'):.3f}")
    span = [(a, b) for a, b in zip(years, years[1:])]
    pairs = []
    for a, b in span:
        x, z = ({r["iso"]: r for r in rows if r["year"] == t and r["people"] > 3000} for t in (a, b))
        pairs += [(z[i]["jobless"] - x[i]["jobless"], math.log(z[i]["suicides"] / z[i]["people"] / (x[i]["suicides"] / x[i]["people"]))) for i in x if i in z and x[i]["suicides"] > 0 and z[i]["suicides"] > 0]
    if len(pairs) > 30:
        mx, my = (statistics.mean(p[k] for p in pairs) for k in (0, 1))
        slope = sum((a - mx) * (b - my) for a, b in pairs) / max(sum((a - mx) ** 2 for a, _ in pairs), 1e-12)
        print(f"suicides against unemployment, year on year: {slope:+.2f}% for each point, {len(pairs)} country-years")

if __name__ == "__main__": main()
