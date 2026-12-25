import subprocess
import zlib

import numpy as np

RATE = 48000


def seed(name):
    return np.random.default_rng(zlib.crc32(name.encode()))


def count(seconds):
    return int(round(seconds * RATE))


def clock(seconds):
    return np.arange(count(seconds)) / RATE


def silence(seconds):
    return np.zeros(count(seconds))


def noise(rng, seconds):
    return rng.standard_normal(count(seconds))


def filtered(x, response, tail=0.25):
    n = x.shape[-1]
    size = 1 << int(np.ceil(np.log2(n + count(tail))))
    f = np.fft.rfftfreq(size, 1 / RATE)
    return np.fft.irfft(np.fft.rfft(x, size) * response(f), size)[..., :n]


def low(x, cut, order=2):
    return filtered(x, lambda f: 1 / (1 + 1j * f / cut) ** order)


def high(x, cut, order=2):
    return filtered(x, lambda f: (1j * f / cut / (1 + 1j * f / cut)) ** order)


def band(x, centre, q=1.0):
    def response(f):
        r = 1j * f / centre / q
        return r / (1 - (f / centre) ** 2 + r)
    return filtered(x, response)


def swept(x, centres, width, frame=1024):
    hop = frame // 4
    window = np.hanning(frame + 1)[:-1]
    padded = np.concatenate([np.zeros(frame), x, np.zeros(2 * frame)])
    out = np.zeros_like(padded)
    f = np.fft.rfftfreq(frame, 1 / RATE) + 1.0
    steps = np.arange(0, len(padded) - frame, hop)
    at = np.clip((steps + frame / 2 - frame) / max(len(x) - 1, 1), 0, 1)
    where = np.interp(at, np.linspace(0, 1, len(centres)), centres)
    for start, centre in zip(steps, where):
        shape = np.exp(-0.5 * (np.log2(f / centre) / width) ** 2)
        out[start:start + frame] += window * np.fft.irfft(np.fft.rfft(padded[start:start + frame] * window) * shape, frame)
    return out[frame:frame + len(x)] / 1.5


def curve(seconds, points):
    t = clock(seconds)
    return np.interp(t, [p[0] for p in points], [p[1] for p in points])


def hump(seconds, attack, decay):
    t = clock(seconds)
    return (1 - np.exp(-t / attack)) * np.exp(-t / decay)


def modes(seconds, partials, strike=0.0008):
    t = clock(seconds)
    out = np.zeros_like(t)
    for f, level, decay in partials:
        if f < RATE * 0.45:
            out += level * np.sin(2 * np.pi * f * t) * np.exp(-t / decay)
    return eased(out * (1 - np.exp(-t / strike)), 0.3)


def present(x, amount, drive=5.0):
    top = np.abs(x).max()
    bent = np.tanh(drive * x / top + 0.35) - np.tanh(0.35)
    upper = low(high(bent, 260, 3), 1500, 2)
    return x + amount * top * upper


def eased(x, share):
    x = x.copy()
    n = max(int(x.shape[-1] * share), 1)
    x[..., -n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
    return x


def drop(seconds, start, end, fall, decay):
    t = clock(seconds)
    f = end + (start - end) * np.exp(-t / fall)
    return eased(np.sin(2 * np.pi * np.cumsum(f) / RATE) * np.exp(-t / decay) * (1 - np.exp(-t / 0.0015)), 0.2)


def glide(freq, harmonics):
    phase = 2 * np.pi * np.cumsum(freq) / RATE
    out = np.zeros(len(phase))
    for k, level in harmonics:
        out += np.where(freq * k < RATE * 0.42, level * np.sin(k * phase), 0.0)
    return out


def crackle(rng, seconds, rate, heavy=2.5):
    n = count(seconds)
    out = np.zeros(n)
    hits = rng.poisson(rate * seconds)
    out[rng.integers(0, n, hits)] = rng.choice([-1, 1], hits) * (rng.pareto(heavy, hits) + 0.2).clip(0, 3)
    return out


def mix(seconds, *parts):
    n = count(seconds)
    wide = any(p[1].ndim == 2 for p in parts)
    out = np.zeros((2, n) if wide else n)
    for at, x, *level in parts:
        start = count(at)
        x = x * (level[0] if level else 1.0)
        room = min(x.shape[-1], n - start)
        if room > 0:
            out[..., start:start + room] += x[..., :room]
    return eased(out, min(0.1, 0.04 / seconds))


def pan(x, where):
    a = (where + 1) * np.pi / 4
    return np.stack([x * np.cos(a), x * np.sin(a)])


def wide(x):
    return x if x.ndim == 2 else np.stack([x, x]) * np.sqrt(0.5)


def impulse(rng, length, dark, before=0.012):
    n = count(length * 1.4)
    t = np.arange(n) / RATE
    out = np.zeros((2, n))
    edges = [90, 250, 700, 1800, 4200, 9000]
    for side in range(2):
        raw = rng.standard_normal(n)
        for i, centre in enumerate(edges):
            hold = length * (1.1 - dark * i / len(edges))
            out[side] += band(raw, centre, 1.1) * np.exp(-6.9 * t / max(hold, 0.05)) * (1 - dark * 0.13 * i)
    build = 1 - np.exp(-t / 0.006)
    out = np.concatenate([np.zeros((2, count(before))), out * build], axis=1)
    return out / np.sqrt(np.sum(out ** 2) / 2)


def room(x, rng, length=0.5, wet=0.2, dark=0.7, before=0.012, dry=1.0):
    x = wide(x)
    answer = impulse(rng, length, dark, before)
    n = x.shape[1] + answer.shape[1]
    size = 1 << int(np.ceil(np.log2(n)))
    tail = np.fft.irfft(np.fft.rfft(x, size) * np.fft.rfft(answer, size), size)[:, :n]
    return dry * np.pad(x, ((0, 0), (0, n - x.shape[1]))) + wet * tail


def faded(x, start=0.0008, end=0.02):
    x = x.copy()
    a, b = max(count(start), 1), max(count(end), 1)
    x[..., :a] *= np.linspace(0, 1, a)
    x[..., -b:] *= np.cos(np.linspace(0, np.pi / 2, b)) ** 2
    return x


def silent_ends(x, before=0.003, after=0.012):
    return np.pad(np.atleast_2d(x), ((0, 0), (count(before), count(after))))


def trimmed(x, floor=-66.0):
    size = np.abs(x).max(axis=0) if x.ndim == 2 else np.abs(x)
    loud = np.nonzero(size > size.max() * 10 ** (floor / 20))[0]
    return x[..., :loud[-1] + 1]


def weighted(x):
    f0, g, q = 1681.974450955533, 3.999843853973347, 0.7071752369554196
    k = np.tan(np.pi * f0 / RATE)
    vh = 10 ** (g / 20)
    vb = vh ** 0.4996667741545416
    a0 = 1 + k / q + k * k
    first = [(vh + vb * k / q + k * k) / a0, 2 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0, 1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    k = np.tan(np.pi * 38.13547087602444 / RATE)
    q = 0.5003270373238773
    a0 = 1 + k / q + k * k
    second = [1, -2, 1, 1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]

    def response(f):
        z = np.exp(-2j * np.pi * f / RATE)
        out = np.ones_like(z)
        for b0, b1, b2, a, a1, a2 in (first, second):
            out *= (b0 + b1 * z + b2 * z * z) / (a + a1 * z + a2 * z * z)
        return out
    return filtered(x, response)


def momentary(x):
    x = np.atleast_2d(x)
    pad = count(0.5)
    power = np.sum(weighted(np.pad(x, ((0, 0), (pad, pad)))) ** 2, axis=0)
    total = np.concatenate([[0], np.cumsum(power)])
    block = count(0.4)
    return -0.691 + 10 * np.log10(max((total[block:] - total[:-block]).max() / block, 1e-12))


def integrated(x):
    x = np.atleast_2d(x)
    power = np.sum(weighted(x) ** 2, axis=0)
    total = np.concatenate([[0], np.cumsum(power)])
    block, hop = count(0.4), count(0.1)
    at = np.arange(0, len(power) - block, hop)
    p = (total[at + block] - total[at]) / block
    p = p[p > 10 ** ((-70 + 0.691) / 10)]
    gate = np.mean(p) * 0.1
    return -0.691 + 10 * np.log10(np.mean(p[p > gate]))


def peak(x):
    x = np.atleast_2d(x)
    n = x.shape[1]
    if n > RATE * 30:
        return float(np.abs(x).max()) * 1.03
    bins = np.fft.rfft(x)
    return float(np.abs(np.fft.irfft(np.pad(bins, ((0, 0), (0, 3 * (bins.shape[1] - 1)))), 4 * n)).max() * 4)


def softened(x, ceiling):
    knee = ceiling * 0.6
    size = np.abs(x)
    over = size > knee
    y = x.copy()
    y[over] = np.sign(x[over]) * (knee + (ceiling - knee) * np.tanh((size[over] - knee) / (ceiling - knee)))
    return y


def levelled(x, target, ceiling=-3.0, measure=momentary):
    top = 10 ** (ceiling / 20)
    for _ in range(6):
        x = x * 10 ** ((target - measure(x)) / 20)
        if peak(x) <= top:
            break
        x = softened(x, top * 0.97)
    if peak(x) > top:
        x = x * top / peak(x)
    return x


def encode(x, path, quality=4.0):
    x = np.atleast_2d(x)
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", str(x.shape[0]), "-i", "-", "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", str(quality), str(path)], input=x.T.astype("<f4").tobytes(), check=True)


def decode(path):
    probe = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=channels", "-of", "csv=p=0", str(path)], capture_output=True, text=True, check=True)
    channels = int(probe.stdout.strip().strip(","))
    raw = subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-i", str(path), "-f", "f32le", "-ar", str(RATE), "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4").reshape(-1, channels).T.astype(float)
