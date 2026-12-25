import json
import sys
import time
from pathlib import Path

import numpy as np

import compose
import dsp
import instruments
from dsp import RATE, count

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "client/assets/music"
CEILING = -4.0


def around(x, answer):
    n = x.shape[1]
    folded = np.zeros((2, n))
    for start in range(0, answer.shape[1], n):
        part = answer[:, start:start + n]
        folded[:, :part.shape[1]] += part
    return np.fft.irfft(np.fft.rfft(x) * np.fft.rfft(folded), n)


def lay(bus, at, x):
    n = bus.shape[1]
    start = count(at) % n
    while x.shape[1] > 0:
        room = min(n - start, x.shape[1])
        bus[:, start:start + room] += x[:, :room]
        x, start = x[:, room:], 0


def voice(score, name, notes, seconds, title):
    opts = score.voices[name]
    beat = 60 / float(score.meta["tempo"])
    make = instruments.ALL[opts["instrument"]]
    rng = dsp.seed(f"{title}/{name}")
    bus = np.zeros((2, seconds))
    side = float(opts.get("pan", 0))
    a = (side + 1) * np.pi / 4
    loose = 0.004 if opts["instrument"] in ("drum", "snare", "timpani", "tick", "spiccato") else 0.011
    for n in notes:
        force = float(np.clip(n.force * rng.normal(1, 0.045), 0.05, 1))
        x = make(rng, n.pitch, n.beats * beat, force)
        x = dsp.pan(x, side) if x.ndim == 1 else x * np.array([[np.cos(a)], [np.sin(a)]]) * np.sqrt(2)
        late = n.at * beat + abs(rng.normal(0, loose)) + (0.02 * notes_below(notes, n) if n.line == "pad" else 0)
        lay(bus, late, x)
    return bus


def notes_below(notes, n):
    return sum(m.at == n.at and m.pitch < n.pitch for m in notes) * 0.4


def render(path, half=False):
    score = compose.read(path)
    notes, spans, beats = compose.play(score)
    beat = 60 / float(score.meta["tempo"])
    size = count(beats * beat)
    dry, wet = np.zeros((2, size)), np.zeros((2, size))
    shares = {}
    for name, opts in score.voices.items():
        own = [n for n in notes if n.voice == name]
        if not own:
            raise ValueError(f"{path.name}: voice {name} never plays")
        bus = voice(score, name, own, size, path.stem)
        bus *= 10 ** ((float(opts.get("level", 0)) - 26 - dsp.integrated(bus)) / 20)
        shares[name] = len(own)
        dry += bus * (1 - 0.35 * float(opts.get("send", 0.4)))
        wet += bus * float(opts.get("send", 0.4))
    hall = dsp.impulse(dsp.seed("hall"), 2.6, 0.75, 0.022)
    x = dry + 0.85 * around(wet, hall)
    f = np.fft.rfftfreq(size, 1 / RATE)
    tone = (1j * f / 34 / (1 + 1j * f / 34)) ** 2 / (1 + 1j * f / 9500)
    x = np.fft.irfft(np.fft.rfft(x) * tone, size)
    x = dsp.levelled(x, float(score.meta["loud"]), CEILING, dsp.integrated)
    folder = OUT / score.meta["mood"]
    folder.mkdir(parents=True, exist_ok=True)
    dsp.encode(x, folder / f"{path.stem}.ogg", 4.0)
    return {"file": path.stem, "mood": score.meta["mood"], "title": score.meta["title"], "tempo": float(score.meta["tempo"]), "meter": int(score.meta["meter"]), "beats": int(beats), "seconds": round(size / RATE, 3), "key": score.meta["key"], "notes": len(notes), "instruments": [f"{v['instrument']}" for v in score.voices.values()]}


def main():
    want = [a for a in sys.argv[1:] if not a.startswith("-")]
    listed = HERE.parents[1] / "client/sound/pieces.json"
    known = {p["file"]: p for p in json.loads(listed.read_text())} if listed.exists() else {}
    for path in sorted((HERE / "scores").glob("*.txt")):
        score = compose.read(path)
        notes, spans, beats = compose.play(score)
        rubs = compose.clashes(notes, spans)
        print(path.stem, len(notes), "notes", round(beats * 60 / float(score.meta["tempo"]), 1), "s, held clashes", rubs, flush=True)
        if "--read" in sys.argv or want and path.stem not in want:
            continue
        start = time.time()
        known[path.stem] = render(path)
        print("rendered in", round(time.time() - start), "s", flush=True)
    listed.write_text("[\n" + ",\n".join(" " + json.dumps(known[k], ensure_ascii=False) for k in sorted(known)) + "\n]\n")


if __name__ == "__main__":
    main()
