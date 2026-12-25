import numpy as np

from dsp import RATE, band, clock, count, crackle, drop, high, low, modes, noise

TABLE = 4096


def hertz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


def cycle(levels):
    x = np.arange(TABLE + 1) / TABLE
    return sum(a * np.sin(2 * np.pi * k * x + 0.7 * k * k) for k, a in enumerate(levels, 1))


def follow(table, freq, phase=0.0):
    at = (phase + np.cumsum(freq) / RATE) % 1.0 * TABLE
    i = at.astype(int)
    part = at - i
    return table[i] * (1 - part) + table[i + 1] * part


def drift(rng, n, speed, depth):
    knots = max(int(n / RATE * speed) + 3, 4)
    return depth * np.interp(np.linspace(0, knots - 1, n), np.arange(knots), rng.standard_normal(knots))


def body(f, peaks):
    return sum(g * np.exp(-0.5 * (np.log2(f / c) / w) ** 2) for c, w, g in peaks)


def arch(n, attack, release, held):
    t = np.arange(n) / RATE
    up = np.clip(t / attack, 0, 1)
    down = np.clip((n / RATE - t) / release, 0, 1)
    return np.sin(up * np.pi / 2) ** 2 * np.sin(down * np.pi / 2) ** 2 * held(t)


STRING_BODY = ((280, 0.7, 1.0), (520, 0.6, 0.9), (1100, 0.7, 0.65), (2600, 0.6, 0.35), (120, 0.9, 0.6))


def bowed(rng, note, beats, force, voices, attack, release, bright, spread=7.0, shake=0.0035, tremor=0.0):
    f = hertz(note)
    seconds = beats + release
    n = count(seconds)
    top = min(int(9000 / f), 40)
    cut = bright * (0.55 + 0.75 * force)
    levels = []
    for k in range(1, top + 1):
        h = f * k
        levels.append(k ** -0.85 * (0.18 + body(h, STRING_BODY)) / (1 + (h / cut) ** 2))
    table = cycle(levels)
    t = np.arange(n) / RATE
    out = np.zeros((2, n))
    for v in range(voices):
        cents = (v - (voices - 1) / 2) / max(voices - 1, 1) * 2 * spread + rng.uniform(-1.5, 1.5) if voices > 1 else 0.0
        rate = rng.uniform(4.9, 5.9)
        onset = np.clip((t - 0.18) / 0.5, 0, 1)
        vibrato = shake * onset * np.sin(2 * np.pi * rate * t + rng.uniform(0, 6.28))
        pitch = f * 2 ** (cents / 1200) * (1 + vibrato + drift(rng, n, 3, 0.0009))
        x = follow(table, pitch, rng.random()) * (1 + drift(rng, n, 4, 0.06))
        late = count(rng.uniform(0, 0.035)) if voices > 1 else 0
        x = np.concatenate([np.zeros(late), x[:n - late]])
        side = (v / max(voices - 1, 1) - 0.5) * 1.1 if voices > 1 else 0.0
        a = (side + 1) * np.pi / 4
        out += np.stack([x * np.cos(a), x * np.sin(a)])
    env = arch(n, min(attack, seconds * 0.45), min(release, seconds * 0.5), lambda t: 0.86 + 0.14 * np.sin(np.pi * np.clip(t / seconds, 0, 1)))
    if tremor:
        env = env * (1 - 0.55 * (0.5 + 0.5 * np.sin(2 * np.pi * tremor * t + np.cumsum(drift(rng, n, 9, 0.8)) * 2 / RATE)))
    rosin = high(low(noise(rng, seconds), 5200, 1), 1400, 1)
    out = out / voices ** 0.5 + 0.010 * rosin
    return out * env * (0.35 + 0.65 * force)


def strings(rng, note, beats, force):
    return bowed(rng, note, beats, force, 7, 0.32, 0.55, 2300)


def soft(rng, note, beats, force):
    return bowed(rng, note, beats, force, 6, 0.75, 1.1, 1250, 8.5)


def cello(rng, note, beats, force):
    return bowed(rng, note, beats, force, 2, 0.13, 0.32, 2100, 3.0, 0.0052)


def basses(rng, note, beats, force):
    return bowed(rng, note, beats, force, 4, 0.22, 0.45, 1300, 5.0, 0.002)


def spiccato(rng, note, beats, force):
    return bowed(rng, note, min(beats, 0.16), force, 5, 0.018, 0.16, 2400, 6.0, 0.0)


def tremolo(rng, note, beats, force):
    return bowed(rng, note, beats, force, 6, 0.4, 0.5, 2300, 9.0, 0.002, 11.5)


def plucked(rng, note, seconds, force, decay, place, bright, stretch):
    f = hertz(note)
    t = clock(seconds)
    out = np.zeros(len(t))
    for k in range(1, 40):
        h = f * k * np.sqrt(1 + stretch * k * k)
        if h > 9500:
            break
        level = abs(np.sin(np.pi * k * place)) / k / (1 + (h / (bright * (0.5 + force))) ** 2)
        life = decay / (1 + 0.22 * (k - 1)) / (1 + h / 5200)
        out += level * np.sin(2 * np.pi * h * t + rng.uniform(-0.3, 0.3)) * np.exp(-t / life)
    return out * (1 - np.exp(-t / 0.0014)) * np.clip((seconds - t) / 0.12, 0, 1)


def harp(rng, note, beats, force):
    long = min(4.0, 1.6 + beats)
    decay = 1.25 * 2 ** ((57 - note) / 24)
    return plucked(rng, note, long, force, decay, 0.36, 2300, 0.00002) * (0.3 + 0.7 * force)


def pizzicato(rng, note, beats, force):
    tap = band(noise(rng, 0.7), 420, 1.2) * np.exp(-clock(0.7) / 0.012)
    return (plucked(rng, note, 0.7, force, 0.22 * 2 ** ((45 - note) / 30), 0.22, 1500, 0.0) + 0.10 * tap) * (0.3 + 0.7 * force)


def piano(rng, note, beats, force):
    f = hertz(note)
    long = min(beats + 0.9, 7.0)
    t = clock(long)
    stiff = 0.00035 * 2 ** ((note - 60) / 14)
    slow = 2.6 * 2 ** ((60 - note) / 20)
    out = np.zeros((2, len(t)))
    for k in range(1, 26):
        h = f * k * np.sqrt(1 + stiff * k * k)
        if h > 7500:
            break
        level = k ** -0.55 * (0.25 + abs(np.sin(np.pi * k / 8.3))) / (1 + (h / (750 + 1500 * force)) ** 2)
        quick = slow / (1 + 0.32 * (k - 1))
        shape = 0.62 * np.exp(-t / (quick * 0.28)) + 0.38 * np.exp(-t / quick)
        for side, cents in ((0, 0.0), (0, 0.55), (1, -0.5), (1, 0.35)):
            out[side] += 0.5 * level * np.sin(2 * np.pi * h * 2 ** (cents / 1200) * t + rng.uniform(0, 0.5)) * shape
    felt = low(noise(rng, 0.08), 500 + 500 * force) * np.exp(-clock(0.08) / 0.009)
    out[:, :len(felt)] += 0.10 * felt
    damp = np.clip((long - t) / 0.45, 0, 1) ** 1.5
    return out * (1 - np.exp(-t / 0.0022)) * damp * (0.2 + 0.8 * force) * 1.1


def horn(rng, note, beats, force):
    return blown(rng, note, beats, force, 0.09, 0.22, [k ** -0.9 for k in range(1, 15)], 0.62, 0.0022, 0.004)


def trombones(rng, note, beats, force):
    a = blown(rng, note, beats, force, 0.06, 0.20, [k ** -0.55 for k in range(1, 22)], 0.42, 0.0012, 0.004)
    b = blown(rng, note, beats, force * 0.95, 0.08, 0.20, [k ** -0.6 for k in range(1, 22)], 0.45, 0.0015, 0.004, 5.0)[:len(a)]
    return np.stack([a + 0.6 * b, b + 0.6 * a]) * 0.6


def clarinet(rng, note, beats, force):
    levels = [1.0, 0.03, 0.55, 0.05, 0.28, 0.06, 0.16, 0.06, 0.09, 0.05, 0.05, 0.03]
    return blown(rng, note, beats, force, 0.06, 0.13, levels, 0.30, 0.0018, 0.012)


def flute(rng, note, beats, force):
    return blown(rng, note, beats, force, 0.08, 0.14, [1.0, 0.42, 0.14, 0.06, 0.03], 0.3, 0.0035, 0.035)


def blown(rng, note, beats, force, attack, release, levels, dull, shake, breath, cents=0.0):
    f = hertz(note) * 2 ** (cents / 1200)
    seconds = beats + release
    n = count(seconds)
    t = np.arange(n) / RATE
    env = arch(n, min(attack, seconds * 0.4), min(release, seconds * 0.5), lambda t: 0.82 + 0.18 * np.sin(np.pi * np.clip(t / seconds, 0, 1)))
    pitch = f * (1 + shake * np.clip((t - 0.25) / 0.5, 0, 1) * np.sin(2 * np.pi * 4.8 * t) + drift(rng, n, 3, 0.0006) - 0.012 * np.exp(-t / 0.02))
    keep = [a if f * k < 9000 else 0.0 for k, a in enumerate(levels, 1)]
    out = np.zeros(n)
    steps = 5
    heat = np.clip(env * (0.35 + 0.65 * force), 0, 1) * (steps - 1)
    for i in range(steps):
        warm = i / (steps - 1)
        table = cycle([a * np.exp(-(k - 1) * dull * (1.25 - warm)) for k, a in enumerate(keep, 1)])
        out += follow(table, pitch) * np.clip(1 - np.abs(heat - i), 0, 1)
    air = band(noise(rng, seconds), min(2.5 * f, 3000), 0.8)
    return (out + breath * 6 * air) * env * (0.35 + 0.65 * force)


def choir(rng, note, beats, force):
    f = hertz(note)
    seconds = beats + 1.0
    n = count(seconds)
    t = np.arange(n) / RATE
    vowel = ((560, 0.28, 1.0), (980, 0.22, 0.55), (2500, 0.25, 0.10), (240, 0.5, 0.5))
    table = cycle([k ** -0.9 * (0.04 + body(f * k, vowel)) for k in range(1, min(int(5000 / f), 36) + 1)])
    out = np.zeros((2, n))
    for v in range(8):
        pitch = f * (1 + rng.normal(0, 0.0045) + 0.0055 * np.sin(2 * np.pi * rng.uniform(4.6, 5.8) * t + rng.uniform(0, 6)) + drift(rng, n, 3, 0.002))
        x = follow(table, pitch, rng.random())
        a = rng.uniform(0.15, 1.42)
        out += np.stack([x * np.cos(a), x * np.sin(a)])
    return out / 8 ** 0.5 * arch(n, min(0.6, seconds * 0.4), 1.0, lambda t: 1.0) * (0.35 + 0.65 * force)


def vibraphone(rng, note, beats, force):
    f = hertz(note)
    long = min(beats + 1.6, 5.0)
    t = clock(long)
    x = modes(long, [(f, 1.0, 1.5), (f * 3.98, 0.16, 0.45), (f * 10.1, 0.04, 0.10)], 0.0025)
    beat = 0.22 * np.sin(2 * np.pi * 4.1 * t)
    return np.stack([x * (1 - beat), x * (1 + beat)]) * (0.3 + 0.7 * force)


def bell(rng, note, beats, force):
    f = hertz(note)
    parts = []
    for r, a, d in ((0.5, 0.2, 1.5), (1.0, 0.9, 1.0), (1.19, 0.45, 0.8), (1.51, 0.35, 0.6), (2.0, 0.6, 0.55), (2.67, 0.2, 0.3), (3.01, 0.15, 0.22)):
        parts += [(f * r * 0.9994, a / 2, 2.0 * d), (f * r * 1.0006, a / 2, 2.0 * d)]
    return low(modes(6.5, parts, 0.003), 2600, 1) * (0.3 + 0.7 * force)


def timpani(rng, note, beats, force):
    f = hertz(note)
    head = low(noise(rng, 1.8), 600 + 700 * force) * np.exp(-clock(1.8) / 0.022)
    x = modes(1.8, [(f, 1.0, 0.50), (f * 1.5, 0.75, 0.40), (f * 1.98, 0.6, 0.30), (f * 2.44, 0.4, 0.20), (f * 2.9, 0.3, 0.14), (f * 3.9, 0.18, 0.08)], 0.0025)
    return (x + 0.4 * head / np.abs(head).max()) * (0.2 + 0.8 * force)


def drum(rng, note, beats, force):
    skin = band(noise(rng, 1.2), 380, 0.7) * np.exp(-clock(1.2) / 0.035)
    x = drop(1.2, 120, 58, 0.03, 0.20) + 0.5 * modes(1.2, [(150, 1.0, 0.11), (236, 0.7, 0.07), (352, 0.5, 0.045)], 0.0015)
    return (x + 0.45 * skin / np.abs(skin).max()) * (0.2 + 0.8 * force)


def snare(rng, note, beats, force):
    wires = high(low(noise(rng, 0.25), 4300, 1), 900, 1) * np.exp(-clock(0.25) / (0.025 + 0.03 * force))
    x = modes(0.25, [(205, 1.0, 0.035), (330, 0.6, 0.026)], 0.0008)
    return (x + 0.8 * wires / np.abs(wires).max()) * (0.12 + 0.88 * force)


def tick(rng, note, beats, force):
    return modes(0.12, [(hertz(note), 1.0, 0.011), (hertz(note) * 1.62, 0.5, 0.007), (hertz(note) * 0.41, 0.5, 0.016)], 0.0008) * (0.3 + 0.7 * force)


def gong(rng, note, beats, force):
    f = hertz(note)
    parts = [(f * r * rng.uniform(0.995, 1.005), a, d) for r, a, d in ((1, 1, 3.0), (1.48, 0.6, 2.6), (2.1, 0.6, 2.2), (2.63, 0.45, 1.8), (3.4, 0.4, 1.4), (4.3, 0.3, 1.0), (5.9, 0.2, 0.7))]
    x = modes(6.0, parts, 0.05)
    wash = band(noise(rng, 6.0), 900, 0.7) * np.exp(-clock(6.0) / 1.1) * (1 - np.exp(-clock(6.0) / 0.25))
    return (x + 0.18 * wash / wash.std()) * (0.3 + 0.7 * force)


ALL = {f.__name__: f for f in (strings, soft, cello, basses, spiccato, tremolo, harp, pizzicato, piano, horn, trombones, clarinet, flute, choir, vibraphone, bell, timpani, drum, snare, tick, gong)}
