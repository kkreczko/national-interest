import argparse
import hashlib
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Lock
from time import sleep, time

SAY = {
    "pl": ("Najpierw spokój w kraju, potem zmiany.", "Ten ruch najlepiej służy sprawie w najbliższych miesiącach."),
    "en": ("Calm at home first, change later.", "This move serves the matter best in the coming months."),
}
FAULTS = ["prose", "cut", "unlisted", "refused", "outage"]
SHEETS = ["whole", "empty", "refused", "prose", "cut", "partial", "types", "invented", "marks", "outage", "reasoned", "spent", "spaces", "fenced", "prefaced", "chunks"]

rules = argparse.ArgumentParser()
rules.add_argument("port", type=int, nargs="?", default=8099)
rules.add_argument("--spread", action="store_true")
rules.add_argument("--keep")
rules.add_argument("--faulty", type=int, default=0)
rules.add_argument("--delay", type=float, default=0.0)
rules.add_argument("--press", default="whole", choices=SHEETS + ["mixed"])
rules.add_argument("--alive", type=float, default=0.0)
rules.add_argument("--thinks", type=int, default=0)
rules.add_argument("--most", type=int, default=0)
rules.add_argument("--log")
SET = rules.parse_args()
LOCK = Lock()
SEEN = [0]
OPEN = [0]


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


def note(line):
    if SET.log:
        with LOCK, open(SET.log, "a", encoding="utf-8") as f:
            f.write(json.dumps({"at": round(time(), 1), **line}) + "\n")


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
            OPEN[0] += 1
            crowd = OPEN[0]
        try:
            self.print_sheet(asked, words, n, crowd)
        finally:
            with LOCK:
                OPEN[0] -= 1

    def wait(self):
        if not SET.alive:
            sleep(SET.delay)
            return False
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("connection", "close")
        self.end_headers()
        until = time() + SET.delay
        while time() < until:
            self.wfile.write(b"\n")
            self.wfile.flush()
            sleep(min(SET.alive, max(until - time(), 0.01)))
        return True

    def print_sheet(self, asked, words, n, crowd):
        room = asked.get("max_tokens", asked.get("max_completion_tokens", 0))
        seen = {"sheet": n, "open": crowd, "room": room, "effort": asked.get("reasoning_effort"), "form": asked.get("response_format", {}).get("type")}
        if SET.most and crowd > SET.most:
            note({**seen, "said": 429})
            self.send_error(429)
            return
        note({**seen, "said": "asked"})
        shape = SHEETS[n % len(SHEETS)] if SET.press == "mixed" else SET.press
        if SET.thinks and SET.thinks + 300 > room:
            shape = "spent"
        said = sheet(words, shape)
        begun = self.wait()
        if SET.keep:
            with LOCK, open(SET.keep, "a", encoding="utf-8") as f:
                f.write(json.dumps({"asked": asked, "said": said}, ensure_ascii=False) + "\n")
        text = json.dumps(said)
        if shape == "outage" and not begun:
            self.send_error(500)
        elif shape == "refused":
            self.reply(words, "", "I cannot help with this.", "stop", begun)
        elif shape == "cut":
            self.reply(words, text[: len(text) // 2], None, "length", begun)
        elif shape == "spent":
            self.reply(words, "", None, "length", begun, "First I look at the drafts.")
        elif shape == "chunks":
            self.reply(words, [{"type": "thinking", "thinking": [{"type": "text", "text": "First I look at the drafts."}]}, {"type": "text", "text": text}], None, "stop", begun)
        else:
            forms = {"empty": "", "prose": "I would rather not.", "spaces": " " * 400, "fenced": f"```json\n{text}\n```", "prefaced": "The form {articles} is kept. Here it is:\n" + text}
            self.reply(words, forms.get(shape, text), None, "stop", begun, "First I look at the drafts." if shape == "reasoned" else None)
        note({**seen, "said": shape})

    def reply(self, words, text, why_not, end, begun=False, thought=None):
        usage = {"prompt_tokens": len(words) // 3, "completion_tokens": 300}
        body = json.dumps({"choices": [{"finish_reason": end, "message": {"content": text, "refusal": why_not, **({"reasoning_content": thought} if thought else {})}}], "usage": usage}).encode()
        if not begun:
            self.send_response(200)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(body)))
            self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", SET.port), Answer).serve_forever()
