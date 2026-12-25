import json
import re
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

import compose
import dsp

ROOT = Path(__file__).resolve().parents[2]
SHEETS = ROOT / "target/sound-check"


def judged(path, short):
    chain = "adelay=600:all=1,apad=pad_dur=0.6," if short else ""
    run = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", str(path), "-af", chain + "ebur128=peak=true:framelog=verbose", "-f", "null", "-"], capture_output=True, text=True, check=True).stderr
    end = run[run.rindex("Summary"):]
    pick = lambda name, text: float(re.search(name + r":\s+(-?[\d.]+|-inf|nan)", text)[1].replace("nan", "-inf"))
    return pick("I", end), pick("LRA", end), pick("Peak", end)


def loudest(path):
    run = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", str(path), "-af", "adelay=600:all=1,apad=pad_dur=0.6,ebur128=metadata=1,ametadata=print:key=lavfi.r128.M:file=-", "-f", "null", "-"], capture_output=True, text=True, check=True).stdout
    return max(float(x) for x in re.findall(r"r128\.M=(-?[\d.]+)", run))


def facts(path, loop):
    x = dsp.decode(path)
    short = x.shape[1] < dsp.RATE * 8
    whole, spread, top = judged(path, short)
    mono = x.mean(axis=0)
    power = np.abs(np.fft.rfft(mono)) ** 2
    f = np.fft.rfftfreq(len(mono), 1 / dsp.RATE)
    total = power.sum() + 1e-20
    row = {
        "name": str(path.relative_to(ROOT / "client/assets").with_suffix("")),
        "seconds": round(x.shape[1] / dsp.RATE, 2),
        "integrated": whole,
        "momentary": loudest(path) if short else None,
        "peak": top,
        "dc": float(np.abs(x.mean(axis=1)).max()),
        "centre": int((f * power).sum() / total),
        "harsh": round(float(power[(f > 2000) & (f < 5000)].sum() / total), 3),
        "edges": float(max(np.abs(x[:, 0]).max(), np.abs(x[:, -1]).max())),
        "octaves": octaves(power, f),
        "kilobytes": round(path.stat().st_size / 1024, 1),
    }
    if short:
        thin = dsp.filtered(x, lambda f: 1 / np.sqrt(1 + (200 / np.maximum(f, 1)) ** 8))
        row["laptop"] = round(dsp.momentary(thin) - dsp.momentary(x), 1)
    if loop:
        step = np.abs(np.diff(x, axis=1))
        join = np.abs(x[:, 0] - x[:, -1])
        row["join"] = float(join.max())
        row["usual"] = float(np.quantile(step, 0.99))
        span = dsp.count(0.4)
        seam = dsp.high(np.concatenate([x[:, -span:], x[:, :span]], axis=1), 2500, 3)
        hiss = np.sqrt(np.convolve(np.sum(seam ** 2, axis=0), np.ones(240) / 240, "same"))[2400:-2400]
        middle = len(hiss) // 2
        row["click"] = round(float(hiss[middle - 240:middle + 240].max() / np.quantile(hiss, 0.99)), 2)
        half = dsp.count(0.05)
        row["before"] = round(20 * np.log10(np.sqrt(np.mean(x[:, -half:] ** 2)) + 1e-12), 1)
        row["after"] = round(20 * np.log10(np.sqrt(np.mean(x[:, :half] ** 2)) + 1e-12), 1)
    return row, x


def octaves(power, f):
    edges = [30, 60, 120, 250, 500, 1000, 2000, 4000, 8000, 16000]
    share = [power[(f >= a) & (f < b)].sum() for a, b in zip(edges, edges[1:])]
    return [round(10 * np.log10(x / (sum(share) + 1e-20) + 1e-9)) for x in share]


def short_loss(row):
    return row.get("laptop", 0) < -7.0


def colour(v):
    stops = np.array([[10, 12, 20], [50, 20, 95], [150, 30, 90], [225, 85, 45], [250, 190, 70], [255, 255, 235]], float)
    at = np.clip(v, 0, 1) * (len(stops) - 1)
    i = np.minimum(at.astype(int), len(stops) - 2)
    return (stops[i] + (stops[i + 1] - stops[i]) * (at - i)[..., None]).astype(np.uint8)


def sheet(name, parts, marks=()):
    SHEETS.mkdir(parents=True, exist_ok=True)
    gap = np.zeros(dsp.count(0.12))
    mono = np.concatenate([p for x in parts for p in (x.mean(axis=0), gap)])
    wide, tall, left, under = 1500, 560, 64, 26
    seconds = len(mono) / dsp.RATE
    frame = 8192 if seconds > 40 else 2048
    padded = np.pad(mono, frame)
    window = np.hanning(frame)
    size = 32768
    f = np.fft.rfftfreq(size, 1 / dsp.RATE)
    edges = np.geomspace(30, 16000, tall + 1)
    first = np.searchsorted(f, edges[:-1])
    last = np.maximum(np.searchsorted(f, edges[1:]), first + 1)
    grid = np.zeros((tall, wide))
    for column in range(wide):
        start = int(column / wide * len(mono)) + frame // 2
        power = np.abs(np.fft.rfft(padded[start:start + frame] * window, size)) ** 2
        grid[:, column] = [power[a:b].max() for a, b in zip(first, last)]
    level = 10 * np.log10(grid / (window.sum() / 2) ** 2 + 1e-14)
    picture = Image.new("RGB", (left + wide, tall + under), (245, 242, 230))
    picture.paste(Image.fromarray(colour((level[::-1] + 100) / 85)), (left, 0))
    pen = ImageDraw.Draw(picture)
    for hz in (50, 100, 200, 400, 800, 1600, 3200, 6400, 12800):
        y = tall - int(np.log(hz / 30) / np.log(16000 / 30) * tall)
        pen.line((left - 6, y, left, y), fill=(0, 0, 0))
        pen.text((4, y - 6), f"{hz} Hz", fill=(0, 0, 0))
    ticks = marks or [(seconds * i / 10, f"{seconds * i / 10:.1f} s") for i in range(10)]
    for at, text in ticks:
        x = left + int(at / seconds * wide)
        pen.line((x, tall if not marks else 0, x, tall + 6), fill=(120, 170, 200))
        pen.text((x + 3, tall + 8), text, fill=(0, 0, 0))
    picture.save(SHEETS / f"{name}.png")


def bookmarks(stem):
    score = compose.read(Path(__file__).resolve().parent / "scores" / f"{stem}.txt")
    beat = 60 / float(score.meta["tempo"])
    out, at = [], 0.0
    for name in score.form:
        out.append((at, f"{name} {at:.0f} s"))
        at += len(score.sections[name]["chords"].split("|")) * float(score.meta["meter"]) * beat
    return out


def main():
    kind = sys.argv[1]
    base = ROOT / "client/assets" / kind
    rows, wrong = [], []
    for folder in sorted(p for p in base.iterdir() if p.is_dir()):
        parts = []
        loops = kind == "music" or folder.name == "ambience"
        for path in sorted(folder.glob("*.ogg")):
            row, x = facts(path, loops)
            rows.append(row)
            parts.append(x)
            if kind == "music":
                sheet(path.stem, [x], bookmarks(path.stem))
            if row["peak"] > -1.0:
                wrong.append(f"{row['name']}: true peak {row['peak']}")
            if row["dc"] > 0.001:
                wrong.append(f"{row['name']}: offset {row['dc']:.4f}")
            if loops and row["join"] > 3 * row["usual"] + 0.0005:
                wrong.append(f"{row['name']}: the loop jumps by {row['join']:.4f}")
            if loops and row["click"] > 2.0:
                wrong.append(f"{row['name']}: a click at the join, {row['click']} times the usual hiss")
            if short_loss(row):
                wrong.append(f"{row['name']}: loses {-row['laptop']} LU on small speakers")
            if not loops and row["edges"] > 0.005:
                wrong.append(f"{row['name']}: starts or ends at {row['edges']:.4f}")
        if kind != "music":
            sheet(folder.name, parts)
    (SHEETS / f"{kind}.json").write_text(json.dumps(rows, indent=1))
    for r in rows:
        print(" ".join(f"{k}={v:.5f}" if k in ("dc", "edges", "join", "usual") else f"{k}={v}" for k, v in r.items() if v is not None))
    print("files", len(rows), "kilobytes", round(sum(r["kilobytes"] for r in rows)))
    for w in wrong:
        print("WRONG", w)
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
