import argparse
import hashlib
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Lock
from time import sleep

SAY = {
    "pl": ("Najpierw spokój w kraju, potem zmiany.", "Ten ruch najlepiej służy sprawie w najbliższych miesiącach."),
    "en": ("Calm at home first, change later.", "This move serves the matter best in the coming months."),
}
FAULTS = ["prose", "cut", "unlisted", "refused", "outage"]

rules = argparse.ArgumentParser()
rules.add_argument("port", type=int, nargs="?", default=8099)
rules.add_argument("--spread", action="store_true")
rules.add_argument("--keep")
rules.add_argument("--faulty", type=int, default=0)
rules.add_argument("--delay", type=float, default=0.0)
SET = rules.parse_args()
LOCK = Lock()
SEEN = [0]


def choose(moves, words):
    rates = [i for i, m in enumerate(moves) if "rate_percent" in m]
    if SET.spread:
        at = int(hashlib.sha256(words.encode()).hexdigest()[:8], 16)
        open_ = rates or list(range(len(moves)))
        return [open_[at % len(open_)]]
    if rates:
        return [rates[-1]] + [i for i in range(len(moves)) if i not in rates][:1]
    if "usual" in moves[0]:
        return [len(moves) - 1]
    return [min(1, len(moves) - 1)]


class Answer(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        try:
            asked = json.loads(self.rfile.read(int(self.headers["content-length"])))
            words = "\n".join(m["content"] for m in asked["messages"])
            line, why = SAY["pl" if "in Polish" in words else "en"]
            moves = json.loads(words.split("<moves>\n")[1].split("\n</moves>")[0])
            said = {"aside": [], "strategy": line, "choices": [{"option": i, "reason": why} for i in choose(moves, words)]}
        except (KeyError, IndexError, ValueError):
            self.send_error(400)
            return
        sleep(SET.delay)
        with LOCK:
            SEEN[0] += 1
            n = SEEN[0]
            if SET.keep:
                with open(SET.keep, "a", encoding="utf-8") as f:
                    f.write(json.dumps({"asked": asked, "said": said}, ensure_ascii=False) + "\n")
        text, why_not, end = json.dumps(said), None, "stop"
        if SET.faulty and n % SET.faulty == 0:
            fault = FAULTS[n // SET.faulty % len(FAULTS)]
            if fault == "outage":
                self.send_error(500)
                return
            if fault == "prose":
                text = "I would rather wait and see."
            if fault == "cut":
                text, end = text[: len(text) // 2], "length"
            if fault == "unlisted":
                text = json.dumps({"aside": [], "strategy": "", "choices": [{"option": 9999, "reason": ""}]})
            if fault == "refused":
                text, why_not = "", "I cannot help with this."
        usage = {"prompt_tokens": len(words) // 3, "completion_tokens": 300}
        body = json.dumps({"choices": [{"finish_reason": end, "message": {"content": text, "refusal": why_not}}], "usage": usage}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", SET.port), Answer).serve_forever()
