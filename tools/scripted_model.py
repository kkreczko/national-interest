import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

SAY = {
    "pl": ("Najpierw spokój w kraju, potem zmiany.", "Ten ruch najlepiej służy sprawie w najbliższych miesiącach."),
    "en": ("Calm at home first, change later.", "This move serves the matter best in the coming months."),
}


def choose(moves):
    rates = [i for i, m in enumerate(moves) if "rate_percent" in m]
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
            said = {"strategy": line, "choices": [{"option": i, "reason": why} for i in choose(moves)]}
        except (KeyError, IndexError, ValueError):
            self.send_error(400)
            return
        usage = {"prompt_tokens": len(words) // 3, "completion_tokens": 300}
        body = json.dumps({"choices": [{"finish_reason": "stop", "message": {"content": json.dumps(said)}}], "usage": usage}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1]) if len(sys.argv) > 1 else 8099), Answer).serve_forever()
