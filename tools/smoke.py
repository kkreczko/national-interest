import json, os, re, socket, struct, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class Client:
    def __init__(self, exe):
        self.saves = tempfile.TemporaryDirectory(prefix="ni-")
        self.p = subprocess.Popen([exe, "serve", "--port", "0", "--saves", self.saves.name], stdout=subprocess.PIPE, stderr=sys.stderr, text=True, cwd=ROOT)
        line = self.p.stdout.readline()
        port = int(re.search(r"READY (\d+)", line)[1])
        self.s = socket.create_connection(("127.0.0.1", port))
        self.s.settimeout(240)
        self.n = 0
        self.pushed = []

    def read(self):
        def take(n):
            b = b""
            while len(b) < n:
                try:
                    c = self.s.recv(n - len(b))
                except TimeoutError:
                    raise SystemExit("the server has been silent for 240 s")
                if not c:
                    raise SystemExit("the server closed the connection")
                b += c
            return b
        return json.loads(take(struct.unpack(">I", take(4))[0]))

    def ask(self, method, **params):
        self.n += 1
        b = json.dumps({"id": self.n, "method": method, "params": params}).encode()
        self.s.sendall(struct.pack(">I", len(b)) + b)
        while True:
            m = self.read()
            if m.get("id") == self.n:
                return m
            self.pushed.append(m)

    def ok(self, method, **params):
        r = self.ask(method, **params)
        if not r["ok"]:
            print("ERROR", method, params, r["error"])
            return None
        return r["result"]

    def turn(self):
        self.pushed = [x for x in self.pushed if x.get("push") == "error"]
        r = self.ask("game.end_turn")
        if not r["ok"]:
            raise SystemExit("the turn did not start: " + r["error"] + "; " + "; ".join(str(x.get("data")) for x in self.pushed if x.get("push") == "error"))
        while not any(x.get("push") == "turn_end" for x in self.pushed):
            self.pushed.append(self.read())


def texts(defs):
    missing = set()
    for lang in ("pl", "en"):
        have = dict(defs["texts"][lang])
        for f in os.listdir(f"{ROOT}/client/i18n/{lang}"):
            if f.endswith(".json"):
                have.update(json.load(open(f"{ROOT}/client/i18n/{lang}/{f}")))
        for a in defs["actions"]:
            for k in ("action." + a["id"], f"action.{a['id']}.desc"):
                if k not in have:
                    missing.add(f"{lang} {k}")
            short = a["id"].split(".")[1]
            for p in a["params"]:
                if p["type"] != "law" and f"param.{a['id']}.{p['id']}" not in have and "param." + p["id"] not in have:
                    missing.add(f"{lang} param.{p['id']} ({a['id']})")
                alias = {"kind": "treaty", "terms": "peace", "level": "mobilization"}.get(p["id"], p["id"])
                for o in p.get("options", []):
                    if not any(k in have for k in (f"choice.{short}.{p['id']}.{o}", f"choice.{p['id']}.{o}", f"{alias}.{o}", "metric." + o, "pillar." + o)):
                        missing.add(f"{lang} choice.{p['id']}.{o} ({a['id']})")
    return sorted(missing)


def main():
    c = Client(sys.argv[1])
    home = sys.argv[3] if len(sys.argv) > 3 else "POL"
    try:
        t = time.time()
        defs = c.ok("static.defs")
        print("definitions", round(time.time() - t, 2), "s")
        absent = texts(defs)
        for m in absent:
            print("MISSING", m)
        t = time.time()
        c.ok("game.new", mode="play", country=home, seed=7, lang="pl", turn_months=1, name="trial")
        print("new game", round(time.time() - t, 2), "s")
        me = next(i for i, x in enumerate(defs["countries"]) if x["iso3"] == home)
        for _ in range(int(sys.argv[2]) if len(sys.argv) > 2 else 3):
            t = time.time()
            c.turn()
            print("month", round(time.time() - t, 2), "s", [x for x in c.pushed if x.get("push") == "error"])
        for m in ("government", "parliament", "parties", "bills", "laws", "elections", "pillars", "assessment", "policies"):
            c.ok("politics." + m)
        c.ok("politics.draft", text="podnieś podatek vat do 25%")
        for m in ("list", "operations", "findings", "conversations", "services", "media"):
            c.ok("people." + m)
        who = c.ok("people.list", limit=1, country=me)["people"][0]["id"]
        for m in ("person", "insider", "conversation", "reasons"):
            c.ok("people." + m, person=who)
        c.ok("people.network", entity=who, depth=2)
        c.ok("people.estimate", country="RUS")
        for m in ("relations", "treaties", "wars", "threats", "offers", "accession", "military"):
            c.ok("nations." + m)
        for m in ("overview", "population"):
            c.ok("society." + m)
        for m in ("world.countries", "world.country", "world.events", "press.issue", "llm.info", "game.saves", "game.status"):
            c.ok(m)
        for layer in ("political", "population", "gdp", "approval", "unrest", "relations", "transport"):
            c.ok("world.map", layer=layer)
        c.ok("world.map", layer="price", good="natural_gas")
        c.ok("world.region", region=0)
        c.ok("world.explain", metric="approval")
        c.ok("world.history", metrics=["gdp_real", "approval"])
        abroad = c.ok("world.country", country="RUS")["politics"]
        if not abroad.get("estimated") or c.ask("world.explain", country="RUS", metric="approval")["ok"]:
            raise SystemExit("a foreign state's exact figures or reasons are served to another player")
        print("ABROAD", abroad["approval"], abroad["stability"])
        c.ok("world.search", kinds=["person", "firm", "party", "country"], search="a")
        paper = c.ok("press.issue")
        for a in paper["articles"][:4]:
            print("NEWSPAPER", a["title"], "|", a["body"][:160])
        for e in c.ok("world.events", min=30)[-12:]:
            print("EVENT", e["title"], "|", e["body"][:120])
        if absent:
            raise SystemExit(f"{len(absent)} interface texts are missing")
    finally:
        c.p.terminate()


if __name__ == "__main__":
    main()
