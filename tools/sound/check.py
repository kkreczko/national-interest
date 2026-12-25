import json
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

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
        "kilobytes": round(path.stat().st_size / 1024, 1),
    }
    if loop:
        step = np.abs(np.diff(x, axis=1))
        join = np.abs(x[:, 0] - x[:, -1])
        row["join"] = float(join.max())
        row["usual"] = float(np.quantile(step, 0.99))
        span = dsp.count(0.4)
        seam = dsp.high(np.concatenate([x[:, -span:], x[:, :span]], axis=1), 2500, 3)
        hiss = np.sqrt(np.convolve(np.sum(seam ** 2, axis=0), np.ones(240) / 240, "same"))[2400:-2400]
        middle = len(hiss) // 2
        row["click"] = round(float(hiss[middle - 240:middle + 240].max() / np.quantile(hiss, 0.95)), 2)
        half = dsp.count(0.05)
        row["before"] = round(20 * np.log10(np.sqrt(np.mean(x[:, -half:] ** 2)) + 1e-12), 1)
        row["after"] = round(20 * np.log10(np.sqrt(np.mean(x[:, :half] ** 2)) + 1e-12), 1)
    return row, x


def sheet(name, parts, size="1500x560"):
    SHEETS.mkdir(parents=True, exist_ok=True)
    gap = np.zeros((2, dsp.count(0.12)))
    joined = np.concatenate([p for x in parts for p in (dsp.wide(x[0]) if x.shape[0] == 1 else x, gap)], axis=1)
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "f32le", "-ar", str(dsp.RATE), "-ac", "2", "-i", "-", "-lavfi", f"pan=mono|c0=0.5*c0+0.5*c1,showspectrumpic=s={size}:scale=log:fscale=log:start=30:stop=16000:drange=90:legend=1", str(SHEETS / f"{name}.png")], input=joined.T.astype("<f4").tobytes(), check=True)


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
                sheet(f"{folder.name}_{path.stem}", [x], "1800x620")
            if row["peak"] > -1.0:
                wrong.append(f"{row['name']}: true peak {row['peak']}")
            if row["dc"] > 0.001:
                wrong.append(f"{row['name']}: offset {row['dc']:.4f}")
            if loops and row["join"] > 3 * row["usual"] + 0.0005:
                wrong.append(f"{row['name']}: the loop jumps by {row['join']:.4f}")
            if loops and row["click"] > 2.0:
                wrong.append(f"{row['name']}: a click at the join, {row['click']} times the usual hiss")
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
