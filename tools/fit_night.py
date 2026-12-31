import csv, json, math, pathlib, statistics as st, sys, collections
ROOT = pathlib.Path(__file__).resolve().parent.parent
csv.field_size_limit(10**8)
def places(path):
    rows = csv.reader(open(path, encoding='utf-8-sig'), delimiter=';')
    head = next(rows)
    at = lambda k: next(j for j, x in enumerate(head) if x.startswith(k))
    who, town, land = at('Liczba wyborców uprawnionych'), at('Gmina'), at('Województwo')
    lists = [j for j, x in enumerate(head) if 'KOMITET' in x.upper()]
    out = []
    for x in rows:
        size, votes = float(x[who] or 0), [float(x[j] or 0) for j in lists]
        if size > 0 and x[land].strip(): out.append((x[land], x[town].strip(), size, sum(votes), votes))
    people = collections.Counter()
    for l, g, s, _, _ in out: people[(l, g)] += s
    kind = lambda l, g: 0 if g.startswith('gm.') else 2 if people[(l, g)] > 80000 else 1
    return [(l, kind(l, g), s, v, p) for l, g, s, v, p in out]
def spread(rows):
    cells = collections.defaultdict(list)
    for r in rows:
        if r[3] > 0: cells[r[:2]].append(r)
    all_votes = sum(r[3] for r in rows)
    total = [sum(r[4][j] for r in rows) for j in range(len(rows[0][4]))]
    top, bottom = 0.0, 0.0
    for j, t in enumerate(total):
        p = t / all_votes
        if p < 0.04: continue
        for l in cells.values():
            n = sum(r[3] for r in l); m = sum(r[4][j] for r in l) / n
            top += sum(r[3] * (r[4][j] / r[3] - m) ** 2 - m * (1 - m) for r in l)
        bottom += all_votes * p * (1 - p)
    return top / bottom
def pace(rows, turnout, seen):
    now = sum(r[3] for r in rows) / sum(r[2] for r in rows)
    ballots = sorted(r[3] * turnout / now for r in rows)
    pts = [(ballots[min(int(q * len(ballots)), len(ballots) - 1)], h) for h, q in seen]
    x, y = st.mean(p[0] for p in pts), st.mean(p[1] for p in pts)
    k = sum((a - x) * (b - y) for a, b in pts) / sum((a - x) ** 2 for a, b in pts)
    return y - k * x, k, pts
def slope(rows):
    lists = range(len(rows[0][4]))
    whole = sum(r[3] for r in rows)
    big = [j for j in lists if sum(r[4][j] for r in rows) / whole > 0.04]
    share = lambda l: [sum(r[4][j] for r in l) / sum(r[3] for r in l) for j in lists]
    cells = collections.defaultdict(list)
    for r in rows:
        if r[3] > 0: cells[r[:2]].append(r)
    lands = {l for l, _ in cells if (l, 0) in cells}
    gap = {l: [a - b for a, b in zip(share(cells.get((l, 1), []) + cells.get((l, 2), [])), share(cells[(l, 0)]))] for l in lands}
    out = []
    for kind in range(3):
        up, down, off, votes = 0.0, 0.0, 0.0, 0.0
        for l in sorted(lands):
            c = sorted(cells.get((l, kind), []), key=lambda r: r[2])
            if len(c) < 20: continue
            n, m = sum(r[3] for r in c), share(c)
            climb, early, came = [0.0] * len(lists), [0.0] * len(lists), 0.0
            half = None
            for r in c:
                u = (came + r[3] / 2) / n
                came += r[3]
                for j in big:
                    climb[j] += (u - 0.5) * (r[4][j] - m[j] * r[3]) / n * 12
                    early[j] += r[4][j]
                if half is None and came >= n / 2: half = came, early[:]
            for j in big:
                up += n * gap[l][j] * climb[j]
                down += n * gap[l][j] ** 2
                off += n * ((m[j] * n - half[1][j]) / (n - half[0]) - half[1][j] / half[0]) ** 2 / (m[j] * (1 - m[j]))
                votes += n
        out.append((up / down, math.sqrt(off / votes)))
    return out
def record():
    polls = json.load(open(ROOT / 'data/politics/exit_polls.json'))['polls']
    pairs = [(a / 100, b / 100) for p in polls for a, b in p['pairs']]
    return math.sqrt(st.mean((a - b) ** 2 / (b * (1 - b)) for a, b in pairs)), st.mean(abs(a - b) for a, b in pairs) * 100, len(polls), len(pairs)
if __name__ == '__main__':
    print('record: rms over sqrt(p(1-p)) %.4f, mean error %.3f points, %d polls, %d pairs' % record())
    rows = places(sys.argv[1])
    for k, n in enumerate(['village', 'town', 'city']):
        l = [math.log(r[2]) for r in rows if r[1] == k and r[2] >= 100]
        print(n, 'stations', len(l), 'mu %.3f sd %.3f' % (st.mean(l), st.pstdev(l)))
    print('cluster %.4f' % spread(rows))
    for n, (a, b) in zip(['village', 'town', 'city'], slope(rows)): print(n, 'lean %.3f drift %.4f' % (a, b))
    a, b, pts = pace(rows, 0.6174, [(5.0, 0.5), (16.0, 0.9949)])
    print('open %.2f h, ballot %.5f h (%.1f s)' % (a, b, b * 3600), pts)
    known = pace(rows, 0.6174, [(0.0, 0.7189), (1.0, 0.9)])[2][0][0]
    print('71.89%% of the stations at %.1f h; the figure was in print at 11.7 h' % (a + b * known))
