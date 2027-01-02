import argparse
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
from pathlib import Path
from time import sleep, time

ROOT = Path(__file__).resolve().parent.parent
rules = argparse.ArgumentParser()
rules.add_argument("--server", default=str(ROOT / "target/shared/release/ni-server"))
rules.add_argument("--data", default=str(ROOT))
rules.add_argument("--country", default="POL")
rules.add_argument("--model", default="scripted")
rules.add_argument("--provider", default="scripted")
rules.add_argument("stand_in", nargs="*")
SET = rules.parse_args()
LAW = "Obniżyć VAT o 1 punkt. Podnieść podatek VAT na koniec roku. Wszyscy mają być szczęśliwi."


def port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    n = s.getsockname()[1]
    s.close()
    return n


class Talker:
    def __init__(self, at):
        for _ in range(200):
            try:
                self.s = socket.create_connection(("127.0.0.1", at))
                break
            except OSError:
                sleep(0.1)
        self.n = 0

    def take(self, count):
        out = b""
        while len(out) < count:
            got = self.s.recv(count - len(out))
            if not got:
                sys.exit("the server closed the connection")
            out += got
        return out

    def ask(self, method, must=False, **params):
        self.n += 1
        body = json.dumps({"id": self.n, "method": method, "params": params}).encode()
        self.s.sendall(struct.pack(">I", len(body)) + body)
        began, first, steps = time(), None, []
        while True:
            m = json.loads(self.take(struct.unpack(">I", self.take(4))[0]))
            if m.get("id") == self.n:
                if not m["ok"] and not must:
                    return None, 0.0, None, []
                if not m["ok"]:
                    sys.exit(f"{method}: {m['error']}")
                return m["result"], time() - began, first, steps
            if m.get("push") in ("talk", "law"):
                d = m["data"]
                if not steps or steps[-1][1] != d["step"]:
                    steps.append((round(time() - began, 1), d["step"]))
                if first is None and (d.get("parts") or d.get("changes")):
                    first = time() - began


home = ROOT / "target/out/waits"
shutil.rmtree(home, ignore_errors=True)
home.mkdir(parents=True)
model, game = port(), port()
provider = {"id": SET.provider, "label": "Scripted", "kind": "open_ai", "base_url": f"http://127.0.0.1:{model}/v1", "model": SET.model, "needs_key": False}
(home / "models.json").write_text(json.dumps({"providers": [provider], "monthly_limit_usd": 10.0}))
stand_in = subprocess.Popen([sys.executable, str(ROOT / "tools/scripted_model.py"), str(model), "--log", str(home / "asked.jsonl"), *SET.stand_in])
server = subprocess.Popen([SET.server, "serve", "--port", str(game)], cwd=SET.data, env={**os.environ, "NI_CONFIG": str(home)}, stdout=subprocess.DEVNULL)
try:
    t = Talker(game)
    t.ask("game.new", must=True, mode="play", country=SET.country, lang="pl", turn_months=1, seed=7, name="Waits")
    person = next(p for p in (f"person:{i}" for i in range(4000)) if t.ask("action.preview", action="people.talk", params={"person": p, "text": "?"})[0])
    for name, method, params in (("talk 1", "talk.send", {"person": person, "text": "Jak idzie praca?"}), ("talk 2", "talk.send", {"person": person, "text": "Co trzeba zmienić?"}), ("law 1", "law.translate", {"text": LAW}), ("law 2", "law.translate", {"text": LAW})):
        r, whole, first, steps = t.ask(method, must=True, **params)
        print(f"{name}: first words {'with the whole' if first is None else f'after {first:.1f} s'}, whole after {whole:.1f} s, by {r.get('by')}, note {r.get('note')}, {steps}")
    for x in map(json.loads, (home / "asked.jsonl").read_text().splitlines()):
        print("  asked", {k: v for k, v in x.items() if k not in ("at", "said")})
finally:
    server.terminate()
    stand_in.terminate()
