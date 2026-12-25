import re
from dataclasses import dataclass, field

STEPS = {"c": 0, "d": 2, "e": 4, "f": 5, "g": 7, "a": 9, "b": 11}
QUALITIES = {
    "": (0, 4, 7), "m": (0, 3, 7), "5": (0, 7, 12), "6": (0, 4, 7, 9), "m6": (0, 3, 7, 9), "7": (0, 4, 7, 10), "m7": (0, 3, 7, 10), "maj7": (0, 4, 7, 11),
    "add9": (0, 4, 7, 14), "madd9": (0, 3, 7, 14), "m9": (0, 3, 7, 10, 14), "maj9": (0, 4, 7, 11, 14), "sus2": (0, 2, 7), "sus4": (0, 5, 7), "7sus4": (0, 5, 7, 10), "dim": (0, 3, 6), "m7b5": (0, 3, 6, 10),
}


def pitch(text):
    m = re.fullmatch(r"([a-g])([#b]?)(-?\d)", text)
    if not m:
        raise ValueError(f"not a note: {text}")
    return 12 * (int(m[3]) + 1) + STEPS[m[1]] + {"": 0, "#": 1, "b": -1}[m[2]]


def root(text):
    return (STEPS[text[0].lower()] + {"": 0, "#": 1, "b": -1}[text[1:]]) % 12


@dataclass
class Chord:
    name: str
    beats: float

    def __post_init__(self):
        head, _, under = self.name.partition("/")
        m = re.fullmatch(r"([A-G][#b]?)(.*)", head)
        if not m or m[2] not in QUALITIES:
            raise ValueError(f"not a chord: {self.name}")
        self.root = root(m[1])
        self.tones = [(self.root + x) % 12 for x in QUALITIES[m[2]]]
        self.bass = root(under) if under else self.root


@dataclass
class Note:
    voice: str
    at: float
    beats: float
    pitch: int
    force: float
    line: str = "tune"


@dataclass
class Score:
    meta: dict = field(default_factory=dict)
    voices: dict = field(default_factory=dict)
    sections: dict = field(default_factory=dict)
    form: list = field(default_factory=list)


def options(words):
    return {k: v for k, v in (w.split("=") for w in words)}


def read(path):
    score, now = Score(), None
    for number, raw in enumerate(path.read_text().splitlines(), 1):
        line = raw.strip()
        if not line:
            continue
        head, _, rest = line.partition(" ")
        rest = rest.strip()
        if head == "voice":
            name, kind, *more = rest.split()
            score.voices[name] = {"instrument": kind, **options(more)}
        elif head == "section":
            words = rest.split()
            now = {"chords": "", "parts": {}, "dyn": (0.6, 0.6)}
            if len(words) == 3 and words[1] == "like":
                old = score.sections[words[2]]
                now = {"chords": old["chords"], "parts": dict(old["parts"]), "dyn": old["dyn"]}
            score.sections[words[0]] = now
        elif head == "form":
            score.form = rest.split()
        elif now is None:
            score.meta[head] = rest
        elif head == "chords":
            now["chords"] = rest
        elif head == "dyn":
            now["dyn"] = tuple(float(x) for x in rest.split())
        elif head.endswith(":"):
            voice = head[:-1]
            if voice not in score.voices:
                raise ValueError(f"{path.name}:{number}: unknown voice {voice}")
            if rest == "-":
                now["parts"].pop(voice, None)
            else:
                now["parts"][voice] = rest
        else:
            raise ValueError(f"{path.name}:{number}: {line}")
    return score


def bars(text, meter, parse, where):
    out = []
    for i, bar in enumerate(text.split("|"), 1):
        items = [parse(w) for w in bar.split()]
        total = sum(x[-1] for x in items)
        if abs(total - meter) > 1e-6:
            raise ValueError(f"{where}, bar {i}: {total} beats instead of {meter}")
        out.append(items)
    return out


def chord_word(meter):
    def parse(w):
        name, _, beats = w.partition(":")
        return name, float(beats or meter)
    return parse


def note_word(w):
    name, _, beats = w.partition(":")
    return name.rstrip("!"), name.endswith("!"), float(beats)


def nearest(tones, last, low, high, size, worn):
    best = None
    pool = [p for p in range(low, high + 1) if p % 12 in tones]

    def grow(picked, start):
        nonlocal best
        if len(picked) == size:
            covered = len({p % 12 for p in picked})
            gaps = [b - a for a, b in zip(picked, picked[1:])]
            cost = 14 * (min(size, len(set(tones))) - covered) + 5 * sum(g < 3 for g in gaps) + 2 * sum(max(0, g - 9) for g in gaps)
            cost += sum(abs(a - b) for a, b in zip(picked, last)) if last else abs(sum(picked) / size - (low + high) / 2)
            cost += sum(2.5 * max(0, worn.get(p, 0) - 1) for p in picked)
            if best is None or cost < best[0]:
                best = (cost, picked)
            return
        for i in range(start, len(pool)):
            if picked and pool[i] - picked[-1] > 12:
                break
            grow(picked + [pool[i]], i + 1)
    grow([], 0)
    return best[1]


def ladder(chord, start):
    out = [p for p in range(start, start + 49) if p % 12 in chord.tones]
    return out


def play(score):
    meter = float(score.meta["meter"])
    notes, spans, at, last = [], [], 0.0, {}
    for name in score.form:
        section = score.sections[name]
        chords = []
        t = 0.0
        for bar in bars(section["chords"], meter, chord_word(meter), f"section {name}, chords"):
            for title, beats in bar:
                chords.append((t, Chord(title, beats)))
                t += beats
        length = t
        first, *more = section["dyn"]
        final = more[-1] if more else first
        level = lambda x: first + (final - first) * x / length
        for voice, text in section["parts"].items():
            opts = score.voices[voice]
            kind, _, rest = text.partition(" ")
            if kind in ("block", "bass", "arp", "chug"):
                notes += pattern(voice, kind, rest, opts, chords, at, level, last)
                continue
            if kind == "beat":
                items = bars(rest, meter, note_word, f"section {name}, {voice}")
                n = int(length / meter)
                items = [items[i % len(items)] for i in range(n)]
            else:
                items = bars(text, meter, note_word, f"section {name}, {voice}")
                if len(items) * meter != length:
                    raise ValueError(f"section {name}, {voice}: {len(items)} bars instead of {length / meter}")
            t, hold = 0.0, {}
            for bar in items:
                for word, accent, beats in bar:
                    tied = word.startswith("_")
                    for p in word.lstrip("_").split("+"):
                        if p == "r":
                            continue
                        n = pitch(p) if p != "x" else pitch(opts.get("note", "c4"))
                        if tied and n in hold:
                            hold[n].beats += beats
                            continue
                        note = Note(voice, at + t, beats, n, min(1.0, level(t) * (1.3 if accent else 1.0)), "tune" if kind != "beat" else "beat")
                        hold[n] = note
                        notes.append(note)
                    t += beats
        spans += [(at + t, c, name) for t, c in chords]
        at += length
    return notes, spans, at


def pattern(voice, kind, rest, opts, chords, at, level, last):
    out = []
    words = rest.split()
    low, high = pitch(opts.get("low", "c3")), pitch(opts.get("high", "c5"))
    for t, chord in chords:
        if kind == "block":
            size = int(words[0]) if words else 3
            picked = nearest(chord.tones, last.get(voice) if len(last.get(voice, [])) == size else None, low, high, size, last.setdefault(voice + "/worn", {}))
            last[voice] = picked
            worn = last[voice + "/worn"]
            last[voice + "/worn"] = {p: worn.get(p, 0) + 1 for p in picked}
            out += [Note(voice, at + t, chord.beats, p, level(t), "pad") for p in picked]
        elif kind == "bass":
            p = low + (chord.bass - low) % 12
            rhythm = [note_word(w) for w in words] or [("0", False, chord.beats)]
            s = 0.0
            while s < chord.beats - 1e-6:
                for step, accent, beats in rhythm:
                    if s >= chord.beats - 1e-6:
                        break
                    beats = min(beats, chord.beats - s)
                    if step != "r":
                        shift = {"0": 0, "5": 7 if (chord.bass + 7) % 12 in chord.tones else 12, "8": 12}[step]
                        out.append(Note(voice, at + t + s, beats, p + shift, min(1.0, level(t + s) * (1.25 if accent else 1.0)), "bass"))
                    s += beats
        else:
            *steps, _, size = words
            step = float(size)
            rungs = ladder(chord, low if kind == "arp" else low + (chord.bass - low) % 12)
            s, i = 0.0, 0
            while s < chord.beats - 1e-6:
                word = steps[i % len(steps)]
                if word != ".":
                    accent = word.endswith("!")
                    out.append(Note(voice, at + t + s, step * float(opts.get("ring", 1)), rungs[int(word.rstrip("!"))], min(1.0, level(t + s) * (1.25 if accent else 0.92 if i % 2 else 1.0)), kind))
                s += step
                i += 1
    return out


def clashes(notes, spans):
    found = []
    for n in notes:
        if n.line != "tune" or n.beats < 0.99:
            continue
        chord = [c for t, c, _ in spans if t <= n.at + 1e-6][-1]
        where = [name for t, c, name in spans if t <= n.at + 1e-6][-1]
        rub = [x for x in chord.tones if (n.pitch - x) % 12 in (1, 11) and n.pitch % 12 not in chord.tones]
        if rub and n.beats >= 2:
            found.append((where, n.at, n.voice, n.pitch, n.beats, chord.name))
    held = [n for n in notes if n.line in ("tune", "pad", "bass")]
    for i, a in enumerate(held):
        for b in held[i + 1:]:
            together = min(a.at + a.beats, b.at + b.beats) - max(a.at, b.at)
            if together >= 1.5 and abs(a.pitch - b.pitch) % 12 in (1, 11):
                where, chord = [(name, c) for t, c, name in spans if t <= max(a.at, b.at) + 1e-6][-1]
                if not {a.pitch % 12, b.pitch % 12} <= set(chord.tones):
                    found.append((where, max(a.at, b.at), a.voice + "+" + b.voice, a.pitch, b.pitch, together, chord.name))
    return found
