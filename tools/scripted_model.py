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
SHEETS = ["whole", "empty", "refused", "prose", "cut", "partial", "types", "invented", "marks", "outage"]

rules = argparse.ArgumentParser()
rules.add_argument("port", type=int, nargs="?", default=8099)
rules.add_argument("--spread", action="store_true")
rules.add_argument("--keep")
rules.add_argument("--faulty", type=int, default=0)
rules.add_argument("--delay", type=float, default=0.0)
rules.add_argument("--press", default="whole", choices=SHEETS + ["mixed"])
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


def sheet(words, shape):
    drafts = json.loads(words.split("<drafts>\n")[1].split("\n</drafts>")[0])
    out = []
    for d in drafts:
        parts = [{"text": f, "rests_on": [{"fact": f"facts.{i}", "says": "none"}]} for i, f in enumerate(d["facts"])] + [{"text": "So it goes.", "rests_on": []}]
        out.append({"id": d["id"], "title": "* " + d["title"], "parts": parts})
    if shape == "partial":
        out = [{k: v for k, v in a.items() if k != ("title", "parts")[i % 2]} for i, a in enumerate(out)]
    if shape == "types":
        out = [{"id": str(a["id"]), "title": None, "parts": "text"} for a in out]
    if shape == "invented":
        for a in out:
            a["parts"] = [{"text": "Janusz Wymyślony lost 987654 votes.", "rests_on": []}]
    if shape == "marks":
        for a in out:
            a["title"] += " [[ %s {x} ]]\n" * 3
            a["parts"] = [{"text": p["text"] + " [[ %d {why} |]] [b] \u00a4", "rests_on": p["rests_on"]} for p in a["parts"]]
    return {"articles": out}


class Answer(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        try:
            asked = json.loads(self.rfile.read(int(self.headers["content-length"])))
            words = "\n".join(m["content"] for m in asked["messages"])
            if "<drafts>" in words:
                self.write(asked, words)
                return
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
        self.reply(words, text, why_not, end)

    def write(self, asked, words):
        with LOCK:
            n = SEEN[0]
            SEEN[0] += 1
        shape = SHEETS[n % len(SHEETS)] if SET.press == "mixed" else SET.press
        said = sheet(words, shape)
        sleep(SET.delay)
        if SET.keep:
            with LOCK, open(SET.keep, "a", encoding="utf-8") as f:
                f.write(json.dumps({"asked": asked, "said": said}, ensure_ascii=False) + "\n")
        text = json.dumps(said)
        if shape == "outage":
            self.send_error(500)
        elif shape == "refused":
            self.reply(words, "", "I cannot help with this.", "stop")
        elif shape == "cut":
            self.reply(words, text[: len(text) // 2], None, "length")
        else:
            self.reply(words, {"empty": "", "prose": "I would rather not."}.get(shape, text), None, "stop")

    def reply(self, words, text, why_not, end):
        usage = {"prompt_tokens": len(words) // 3, "completion_tokens": 300}
        body = json.dumps({"choices": [{"finish_reason": end, "message": {"content": text, "refusal": why_not}}], "usage": usage}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", SET.port), Answer).serve_forever()
