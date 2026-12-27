import re, sys, statistics as s
for p in sys.argv[1:]:
    t = open(p).read()
    rows = [l for l in t.splitlines() if l.startswith("W ")]
    v = lambda k: [float(x) for l in rows for x in re.findall(k, l)]
    u, d, h, f, c = v(r"unemployment ([\d.]+)"), v(r"defaults (\d+)"), v(r"hyperinflations (\d+)"), v(r"failures (\d+)"), v(r"\| ([\d.]+) s:")
    print(p.split("/")[-1], len(rows), "unemp mean", round(s.mean(u), 2), "last", u[-1:], "defaults", sum(d), d[-1:], "hyper", sum(h), h[-1:], "fail", sum(f), f[-1:], "s/yr", round(s.mean(c), 1) if c else "-", [round(x, 1) for x in c[::8]])
