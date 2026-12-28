import csv, json, math, pathlib, statistics, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
record = {}
for x in json.loads(pathlib.Path(sys.argv[2]).read_text())[1]:
    if x["value"]:
        record.setdefault(x["countryiso3code"], {})[int(x["date"])] = x["value"]
rules = json.loads((ROOT / "data/society/road_rules.json").read_text())
first, last = int(sys.argv[3]), int(sys.argv[4])
rows = {}
for r in csv.DictReader(open(sys.argv[1])):
    rows.setdefault(r["iso"], {})[int(r["year"])] = r
points = []
for k in sorted(rows):
    years = [y for y in range(first, last + 1) if y in rows[k]]
    if len(years) < last - first + 1 or not record.get(k, {}).get(first) or not record[k].get(last):
        continue
    end = rows[k][last]
    others = sum(math.log(float(end[p])) for p in ("traffic", "speed", "drink", "safety", "roads", "walkers"))
    income = statistics.mean(math.log(float(rows[k][y]["income"]) / rules["renewal_income"]) for y in years)
    seen = math.log(record[k][last] / record[k][first])
    points.append((income, -(seen - others) / (last - first), seen, others, math.log(float(end["rate"]) / float(rows[k][first]["rate"]))))


def line(p):
    mx, my = statistics.mean(x[0] for x in p), statistics.mean(x[1] for x in p)
    b = sum((x[0] - mx) * (x[1] - my) for x in p) / sum((x[0] - mx) ** 2 for x in p)
    return my - b * mx, b


def error(p, law):
    low, high = rules["renewal_bound"]
    return statistics.mean(abs(x[2] - x[3] + (last - first) * min(max(law[0] + law[1] * x[0], low), high)) for x in p)


law = line(points)
print(f"{len(points)} states: renewal [{law[0]:.4f}, {law[1]:.4f}], correlation {statistics.correlation([x[0] for x in points], [x[1] for x in points]):.2f}")
print(f"mean absolute error of the logarithm: fit {error(points, law):.3f}, the law in the rules {error(points, rules['renewal']):.3f}, no change {statistics.mean(abs(x[2]) for x in points):.3f}, the run itself {statistics.mean(abs(x[4] - x[2]) for x in points):.3f}")
for name, a, b in (("even states from odd", points[1::2], points[0::2]), ("odd states from even", points[0::2], points[1::2])):
    print(f"{name}: error {error(b, line(a)):.3f}, no change {statistics.mean(abs(x[2]) for x in b):.3f}")
