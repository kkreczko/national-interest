import collections
import concurrent.futures
import json
import math
import random
import re
import sys
import time

from smoke import Client

LAWS = ["podnieś podatek vat do 25%", "obniż podatek dochodowy do 12%", "zalegalizuj marihuanę", "zakaż aborcji", "podwój wydatki na wojsko",
        "podnieś wiek emerytalny do 70 lat", "wprowadź cła 30% na chiny", "znieś kontrolę przepływu kapitału", "próg wyborczy 8%", "raise the minimum wage by 20%", "ban crypto mining"]
SAY = ["Pomóż mi, a nie pożałujesz.", "Co sądzisz o rządzie?", "Wiem, co zrobiłeś.", "Potrzebuję twojego głosu.", "Zapłacę ci za milczenie."]
MARK = re.compile(r"\{[a-z_]+\}|#[a-z]+\.[a-z]|\b(event|cause|result|warn|why|action|talk|press|finding|memory)\.[a-z_]+\.?[a-z_.]*\b")


def walk(v, path=""):
    if isinstance(v, dict):
        for k, x in v.items():
            yield from walk(x, f"{path}.{k}")
    elif isinstance(v, list):
        for x in v:
            yield from walk(x, path + "[]")
    else:
        yield path, v


class Monkey:
    def __init__(self, exe, iso, seed, limit):
        self.r = random.Random(f"{iso}{seed}")
        self.c = Client(exe)
        self.iso, self.end = iso, time.time() + limit
        self.stats, self.bad, self.times = collections.Counter(), collections.Counter(), []
        self.defs = self.c.ok("static.defs")
        self.me = next(i for i, x in enumerate(self.defs["countries"]) if x["iso3"] == iso)
        if self.c.ok("game.new", mode="play", country=iso, seed=seed, lang=self.r.choice(["pl", "en"]), turn_months=1, name="małpa") is None:
            self.c.p.kill()
            raise SystemExit(f"{iso}: serwer odmówił założenia partii")
        self.pool = {}
        self.why = collections.defaultdict(collections.Counter)

    def near(self, kinds, abroad):
        key = (tuple(kinds), abroad)
        if key not in self.pool or self.r.random() < 0.05:
            q = {"kinds": list(kinds), "search": ""}
            if not abroad:
                q["country"] = self.me
            self.pool[key] = [x["id"] for x in self.c.ok("world.search", **q) or []]
        return self.r.choice(self.pool[key]) if self.pool[key] else None

    def value(self, p):
        r, t = self.r, p["type"]
        if t == "choice":
            return r.choice(p["options"]) if p["options"] else None
        if t == "number":
            v = p["min"] + (p["max"] - p["min"]) * r.random() ** (6 if p["max"] - p["min"] > 1000 else 2)
            return round(v) if p["unit"] in ("months", "id", "index") else v
        if t in ("region", "country"):
            e = self.near([t], r.random() < 0.6)
            return int(e.split(":")[1]) if e else None
        if t == "entity":
            return self.near(p["kinds"], r.random() < 0.4)
        if t in ("good", "industry", "policy"):
            return r.choice(self.defs[{"good": "goods", "industry": "industries", "policy": "policies"}[t]])["id"]
        if t == "bool":
            return r.random() < 0.5
        if t == "law":
            return r.choice(LAWS)
        if t == "insiders":
            return [x for x in {self.near(["person"], False) for _ in range(r.randrange(3))} if x]
        return r.choice(SAY)

    def check(self, what, answer):
        for path, v in walk(answer):
            if isinstance(v, float) and not math.isfinite(v):
                self.bad[f"{what}{path}: {v}"] += 1
            if isinstance(v, str) and " " in v and MARK.search(v):
                self.bad[f"{what}{path}: {v[:90]}"] += 1

    def move(self):
        a = self.r.choice([x for x in self.defs["actions"] if not x["editor"]])
        params = {p["id"]: self.value(p) for p in a["params"] if not p["optional"] or self.r.random() < 0.5}
        params = {k: v for k, v in params.items() if v is not None}
        q = dict(action=a["id"], params=params, country=self.me)
        seen = self.c.ask("action.preview", **q)
        if not seen["ok"]:
            self.stats["odmowa " + a["id"]] += 1
            self.why[a["id"]][str(seen["error"])[:90]] += 1
            return
        self.check("podgląd " + a["id"], seen["result"])
        done = self.c.ask("action.execute", **q)
        self.stats[("wykonano " if done["ok"] else "nie wykonano ") + a["id"]] += 1
        if done["ok"]:
            self.check("wynik " + a["id"], done["result"])

    def crisis(self):
        d = self.c.ok("climate.disasters", country=f"country:{self.me}") or {"active": []}
        ready = [a for x in d["active"] for a in x.get("decisions") or [] if not a["blocked"]]
        picked = {(a["action"], a["params"].get("disaster"), a["params"].get("country")): a for a in self.r.sample(ready, min(2, len(ready)))}
        for a in picked.values():
            done = self.c.ask("action.execute", action=a["action"], params=a["params"], country=self.me)
            self.stats[("wykonano " if done["ok"] else "nie wykonano ") + a["action"]] += 1
            if done["ok"]:
                self.check("wynik " + a["action"], done["result"])
            elif "za mało kapitału" not in done["error"]:
                self.bad[f"gotowa decyzja odrzucona {a['action']}: {done['error']}"] += 1

    def look(self):
        plain = ["economy.overview", "economy.budget", "economy.trade", "economy.finance", "economy.shadow", "economy.crypto", "economy.energy", "economy.projects", "economy.regions",
                 "politics.government", "politics.parliament", "politics.parties", "politics.pressure", "politics.bills", "politics.elections", "politics.pillars", "politics.assessment",
                 "people.services", "people.operations", "people.findings", "people.media", "nations.relations", "nations.wars", "nations.threats", "nations.offers", "nations.military",
                 "society.overview", "society.population", "press.issue", "world.country", "game.status"]
        m = self.r.choice(plain)
        r = self.c.ask(m, country=self.me)
        self.check(m, r.get("result"))
        if not r["ok"]:
            self.bad[f"{m}: {r['error']}"] += 1
        who = self.near(["person"], self.r.random() < 0.3)
        if who:
            self.check("people.person", self.c.ask("people.person", person=who).get("result"))
            if self.r.random() < 0.3:
                t = self.c.ask("talk.send", person=who, text=self.r.choice(SAY))
                self.check("talk.send", t.get("result"))
                self.stats["rozmowa " + ("ok" if t["ok"] else t["error"][:40])] += 1

    def play(self):
        months = 0
        try:
            while time.time() < self.end:
                for _ in range(6):
                    self.move()
                self.crisis()
                for _ in range(3):
                    self.look()
                t = time.time()
                self.c.turn()
                self.times.append(time.time() - t)
                for x in self.c.pushed:
                    if x.get("push") == "error":
                        self.bad[f"tura: {str(x['data'])[:160]}"] += 1
                months += 1
                if months % 6 == 0:
                    self.check("zdarzenia", self.c.ok("world.events", min=5))
        except SystemExit as e:
            self.bad[f"SERWER PADŁ po {months} miesiącach: {e}"] += 1
        finally:
            self.c.p.kill()
        return self.iso, months, max(self.times or [0]), self.stats, self.bad, dict(self.why)


def run(job):
    return Monkey(*job).play()


if __name__ == "__main__":
    exe, limit = sys.argv[1], float(sys.argv[2])
    jobs = [(exe, iso, int(sys.argv[4]) if len(sys.argv) > 4 else 1, limit) for iso in sys.argv[3].split(",")]
    total, bad = collections.Counter(), collections.Counter()
    why = collections.defaultdict(collections.Counter)
    with concurrent.futures.ProcessPoolExecutor(len(jobs)) as pool:
        for iso, months, slowest, s, b, w in pool.map(run, jobs):
            print(iso, "miesiące:", months, "najdłuższa tura:", round(slowest, 2), "s", "wykonano:", sum(v for k, v in s.items() if k.startswith("wykonano")))
            total += s
            bad += b
            for k, v in w.items():
                why[k] += v
    never = {k.split(" ", 1)[1] for k in total if k.startswith("odmowa")} - {k.split(" ", 1)[1] for k in total if k.startswith("wykonano")}
    print("nigdy nie przeszły:")
    for k in sorted(never):
        print("  ", k, "|", "; ".join(f"{e} ({n})" for e, n in why[k].most_common(2)))
    for k, v in bad.most_common(40):
        print(v, k)
    print("problemy:", len(bad))
