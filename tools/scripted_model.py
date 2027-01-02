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
rules.add_argument("--first", type=float, default=0.0)
rules.add_argument("--pace", type=float, default=0.0)
rules.add_argument("--reasons", type=int, default=0)
rules.add_argument("--reasons-low", type=int, default=0)
rules.add_argument("--always", action="store_true")
rules.add_argument("--loose", action="store_true")
rules.add_argument("--no-schema", action="store_true")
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


def spoken(words):
    report = json.loads(words.split("<report>\n")[1].split("\n</report>")[0])
    fact = next((k for k, v in report.items() if isinstance(v, str)), next(iter(report)))
    say = ["Słucham, panie premierze, i odpowiem wprost.", "Sprawa jest mi dobrze znana, bo zajmuję się nią od dawna.", "Moim zdaniem trzeba działać spokojnie i po kolei, bez pośpiechu.", "Proszę powiedzieć, czego pan ode mnie oczekuje, a zrobię, co będzie można."]
    kinds = ["speech", "fact", "opinion", "speech"]
    parts = [{"text": t, "kind": k, "rests_on": [{"fact": fact, "says": "none"}] if k == "fact" else []} for t, k in zip(say, kinds)]
    return {"parts": parts, "leader_demands": [], "leader_offers": [], "attitude": 0.0, "commitments": [], "threat": "none", "leader_promised": []}


def drafted(words):
    law = json.loads(words.split("<law>\n")[1].split("\n</law>")[0])
    points = [p.strip() for p in law.replace("\n", ".").split(".") if p.strip()]
    found = [(w, k) for w, k in (("VAT", "vat"), ("emeryt", "pension_level")) if w in law]
    changes = [{"op": "set_policy", "quote": p, "names": w, "policy": k, "change": "by", "value": -1} for p in points for w, k in found if w in p]
    left = [{"quote": p, "why": "Tego nie da się zapisać."} for p in points if not any(w in p for w, _ in found)]
    return {"title": "Ustawa o zmianach", "changes": changes, "unsupported": left, "explanation": "Ustawa zmienia to, o czym mówi jej tekst."}


def loosely(said):
    said = dict(said)
    for k in [k for k, v in said.items() if v == [] or v == "none"]:
        del said[k]
    for p in said.get("parts", []):
        p["kind"] = p["kind"].capitalize()
        p["rests_on"] = [x["fact"] for x in p["rests_on"]] or None
    for c in said.get("changes", []):
        c["value"] = f"{c['value']}%"
    return "Oto odpowiedź {JSON}:\n```json\n" + json.dumps({"answer": said}, ensure_ascii=False, indent=1) + "\n```"


def form(shape, whole, name=""):
    if "$ref" in shape:
        return form(whole["$defs"][shape["$ref"].split("/")[-1]], whole, name)
    if "anyOf" in shape:
        return form(shape["anyOf"][0], whole, name)
    if "enum" in shape:
        return "none" if "none" in shape["enum"] else shape["enum"][0]
    kind = shape.get("type")
    if kind == "object":
        return {k: form(v, whole, k) for k, v in shape.get("properties", {}).items()}
    if kind == "array":
        return [form(shape["items"], whole)] if name == "parts" else []
    return {"number": 0, "integer": 0, "boolean": False}.get(kind, "So it goes." if name == "text" else "")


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
            if "<leader>" in words and "<report>" in words or "<law>\n" in words:
                self.speak(asked, words, spoken(words) if "<report>" in words else drafted(words))
                return
            shape = asked.get("response_format", {}).get("json_schema", {}).get("schema")
            if shape and "<moves>" not in words:
                sleep(max(SET.delay, SET.first))
                self.reply(words, json.dumps(form(shape, shape)), None, "stop")
                return
            line, why = SAY["pl" if "in Polish" in words else "en"]
            moves = json.loads(words.split("<moves>\n")[1].split("\n</moves>")[0])
            said = {"aside": [], "strategy": line, "choices": [{"option": i, "reason": why} for i in choose(moves, words)]}
        except BrokenPipeError:
            return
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

    def speak(self, asked, words, said):
        body = {k: asked[k] for k in ("thinking", "reasoning", "reasoning_effort") if k in asked}
        if SET.always and (asked.get("thinking") == {"type": "disabled"} or asked.get("reasoning_effort") == "none"):
            self.refuse("This model always reasons: thinking cannot be disabled")
            return
        if SET.no_schema and asked.get("response_format", {}).get("type") == "json_schema":
            self.refuse("This response_format type is unavailable now")
            return
        off = asked.get("thinking") == {"type": "disabled"} or "none" in (asked.get("reasoning_effort"), asked.get("reasoning", {}).get("effort"))
        low = "low" in (asked.get("reasoning_effort"), asked.get("reasoning", {}).get("effort"))
        thought = 0 if off else SET.reasons_low if low else SET.reasons
        text = loosely(said) if SET.loose else json.dumps(said, ensure_ascii=False)
        tokens = [text[i:i + 3] for i in range(0, len(text), 3)]
        pace = 1.0 / SET.pace if SET.pace else 0.0
        note({"said": "asked", "letters": len(words), "asks": body, "stream": asked.get("stream"), "form": asked.get("response_format", {}).get("type"), "reasons": thought, "answers": len(tokens)})
        sleep(SET.first)
        usage = {"prompt_tokens": len(words) // 3, "completion_tokens": thought + len(tokens)}
        if not asked.get("stream"):
            sleep((thought + len(tokens)) * pace)
            self.reply(words, text, None, "stop")
            return
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.send_header("connection", "close")
        self.end_headers()
        began = time()
        for n in range(thought + len(tokens)):
            sleep(max(began + n * pace - time(), 0.0))
            self.event({"choices": [{"delta": {"reasoning_content": "hm"} if n < thought else {"content": tokens[n - thought]}}]})
        self.event({"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": usage})
        self.wfile.write(b"data: [DONE]\n\n")

    def event(self, said):
        self.wfile.write(f"data: {json.dumps(said)}\n\n".encode())
        self.wfile.flush()

    def refuse(self, why):
        body = json.dumps({"error": {"message": why}}).encode()
        self.send_response(400)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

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
