import json, math, pathlib, sys
import numpy as np
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from country_common import RAW

HERE = RAW / "onward"
FIRST, LAST = 1996, 2019


def bank(name):
    out = {}
    for x in json.loads((HERE / f"{name}.json").read_text())[1]:
        if x["value"] is not None and x["countryiso3code"]: out.setdefault(x["countryiso3code"], {})[int(x["date"])] = x["value"]
    return out


def calm():
    out = {}
    for x in json.loads((RAW / "lenders/GOV_WGI_PV.EST.json").read_text())["source"]["data"]:
        at = {v["concept"]: v["id"] for v in x["variable"]}
        if x["value"] is not None: out.setdefault(at["Country"], {})[int(at["Time"][2:])] = min(max(x["value"] / 5 + 0.5, 0), 1)
    return out


def within(rows, names, label):
    rows = [r for r in rows if all(math.isfinite(v) for v in r[2:])]
    states = sorted({r[0] for r in rows})
    a = np.array([r[2:] for r in rows])
    s = np.array([states.index(r[0]) for r in rows])
    t = np.array([r[1] for r in rows])
    for _ in range(200):
        for k in (s, t):
            for g in np.unique(k): a[k == g] -= a[k == g].mean(axis=0)
    y, m = a[:, 0], a[:, 1:]
    b = np.linalg.solve(m.T @ m, m.T @ y)
    e = y - m @ b
    inv = np.linalg.inv(m.T @ m)
    meat = sum(np.outer(v, v) for v in (m[s == g].T @ e[s == g] for g in range(len(states))))
    se = np.sqrt(np.diag(inv @ meat @ inv))
    print(f"{label}: {len(rows)} years of {len(states)} states, " + ", ".join(f"{n} {v:+.3f} (error {q:.3f})" for n, v, q in zip(names, b, se)))


def log(t, k, y): v = t.get(k, {}).get(y, 0); return math.log(v) if v > 0 else float("nan")


if __name__ == "__main__":
    pv, murder, rich = calm(), bank("VC.IHR.PSRC.P5"), bank("NY.GDP.PCAP.KD")
    at = lambda t, k, y: t.get(k, {}).get(y, float("nan"))
    span = [(k, y) for k in pv for y in range(FIRST, LAST + 1)]
    for name, label in (("ST.INT.ARVL", "visitors"), ("ST.INT.RCPT.CD", "their money")):
        seen = bank(name)
        within([(k, y, log(seen, k, y), at(pv, k, y), log(murder, k, y), log(rich, k, y)) for k, y in span], ["stability", "murders", "income"], label)
        within([(k, y, log(seen, k, y), at(pv, k, y), log(rich, k, y)) for k, y in span], ["stability", "income"], label + ", without murders")
    for name, label in (("NE.GDI.FTOT.ZS", "investment"), ("BX.KLT.DINV.WD.GD.ZS", "investment from abroad")):
        seen = bank(name)
        within([(k, y, log(seen, k, y), at(pv, k, y), log(rich, k, y)) for k, y in span], ["stability", "income"], label)
        within([(k, y, log(seen, k, y), at(pv, k, y - 1), log(rich, k, y - 1)) for k, y in span], ["stability", "income"], label + ", a year later")
    move, people = bank("SM.POP.NETM"), bank("SP.POP.TOTL")
    within([(k, y, 100 * at(move, k, y) / at(people, k, y), at(pv, k, y), log(rich, k, y)) for k, y in span], ["stability", "income"], "net migration, percent of people")
