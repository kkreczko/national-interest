import sys
from pathlib import Path

import numpy as np

import dsp
from dsp import RATE, band, clock, count, crackle, curve, drop, faded, glide, high, low, mix, modes, noise, pan, present, room, swept

OUT = Path(__file__).resolve().parents[2] / "client/assets/sound"

LEVELS = {
    "touch": -42.0,
    "interface": -28.0,
    "map": -31.0,
    "turn": -26.0,
    "state": -23.0,
    "war": -21.0,
    "disaster": -21.0,
    "exchange": -22.0,
    "matter": -21.0,
    "ambience": -36.0,
}

WOOD = {
    "desk": [(172, 1.0, 0.055), (288, 0.7, 0.042), (431, 0.5, 0.030), (645, 0.34, 0.021), (1010, 0.2, 0.013), (1620, 0.1, 0.007)],
    "door": [(118, 1.0, 0.075), (196, 0.8, 0.060), (327, 0.55, 0.040), (512, 0.3, 0.026), (870, 0.14, 0.014)],
    "gavel": [(318, 1.0, 0.050), (546, 0.8, 0.040), (905, 0.55, 0.028), (1430, 0.32, 0.018), (2260, 0.14, 0.010)],
    "staff": [(92, 1.0, 0.110), (171, 0.8, 0.085), (283, 0.5, 0.055), (468, 0.3, 0.034), (790, 0.14, 0.018)],
    "key": [(520, 1.0, 0.014), (890, 0.6, 0.010), (1480, 0.35, 0.007), (2350, 0.15, 0.004)],
    "table": [(236, 1.0, 0.030), (402, 0.6, 0.022), (688, 0.35, 0.014), (1240, 0.15, 0.008)],
}


def scaled(partials, pitch=1.0, stretch=1.0):
    return [(f * pitch, a, d * stretch) for f, a, d in partials]


def knock(rng, kind, pitch=1.0, stretch=1.0, contact=0.25, bright=2400):
    parts = [(f * rng.uniform(0.985, 1.015), a * rng.uniform(0.85, 1.15), d) for f, a, d in scaled(WOOD[kind], pitch, stretch)]
    long = max(d for _, _, d in parts) * 8 + 0.02
    skin = low(noise(rng, long), bright) * np.exp(-clock(long) / 0.0022)
    return modes(long, parts) + contact * skin / np.abs(skin).max()


def paper(rng, seconds, shape, bright=3600, grain=900, body=0.35, path=None):
    env = curve(seconds, shape)
    air = swept(noise(rng, seconds), path or [bright * 0.7, bright, bright * 0.8], 0.75)
    fibres = band(crackle(rng, seconds, grain), bright * 0.9, 0.6)
    sheet = band(noise(rng, seconds), 420, 0.8)
    wave = 1 + 0.35 * np.interp(clock(seconds), np.linspace(0, seconds, 14), rng.uniform(-1, 1, 14))
    parts = [air / air.std(), 0.8 * fibres / fibres.std(), body * sheet / sheet.std()]
    return low(sum(parts) * env * wave, 7000, 1)


def coin(rng, base, decay=0.11):
    ratios = [1.0, 1.47, 2.09, 2.56, 3.39]
    parts = [(base * r * rng.uniform(0.99, 1.01), 1.0 / (1 + 0.8 * i), decay / (1 + 0.55 * i)) for i, r in enumerate(ratios)]
    long = decay * 7
    return modes(long, parts, 0.0004) + 0.25 * modes(long, [(base * 0.41, 1.0, 0.012)])


def bell(base, decay, seconds, ratios=((0.5, 0.35, 1.6), (1.0, 1.0, 1.0), (1.19, 0.5, 0.8), (1.51, 0.35, 0.6), (2.0, 0.55, 0.5), (2.67, 0.22, 0.3), (3.01, 0.18, 0.24), (4.1, 0.08, 0.15))):
    parts = []
    for r, a, d in ratios:
        parts += [(base * r * 0.9992, a * 0.5, decay * d), (base * r * 1.0009, a * 0.5, decay * d)]
    return modes(seconds, parts, 0.0012)


def bar(pitch, decay=0.32):
    return modes(decay * 6, [(pitch, 1.0, decay), (pitch * 3.93, 0.22, decay * 0.22), (pitch * 9.2, 0.06, decay * 0.07)], 0.0018)


def brass(freq, seconds, attack=0.07, release=0.22, shine=1.0):
    t = clock(seconds)
    env = np.minimum(1, t / attack) ** 1.4 * np.clip((seconds - t) / release, 0, 1) ** 1.3
    wander = freq * (1 + 0.0016 * np.sin(2 * np.pi * 4.7 * t) * np.clip(t / 0.3, 0, 1))
    phase = 2 * np.pi * np.cumsum(wander) / RATE
    out = np.zeros_like(t)
    for k in range(1, 11):
        out += np.sin(k * phase) * k ** -0.7 * np.exp(-k * (0.62 - 0.33 * shine * env)) * env
    return out


def ui_hover(rng):
    return modes(0.05, [(640 * rng.uniform(0.97, 1.03), 1.0, 0.007), (1130, 0.3, 0.004)], 0.002)


def ui_press(rng):
    return mix(0.09, (0, knock(rng, "key", rng.uniform(0.94, 1.04), 1.3, 0.5, 2800)), (0.004, knock(rng, "table", 1.05, 0.6, 0.0), 0.5))


def ui_tab(rng):
    return mix(0.13, (0, paper(rng, 0.09, [(0, 0), (0.008, 1), (0.03, 0.4), (0.09, 0)], 3000, 700, 0.5), 0.35), (0.055, knock(rng, "key", 0.8, 0.8, 0.3), 0.7))


def ui_toggle(rng):
    return mix(0.1, (0, modes(0.04, [(1240, 0.7, 0.006), (2010, 0.3, 0.004)])), (0.034, knock(rng, "key", 0.72, 1.1, 0.4), 1.0))


def ui_open(rng):
    return mix(0.3, (0, paper(rng, 0.24, [(0, 0), (0.05, 0.6), (0.13, 1), (0.24, 0)], 2300, 500, 0.6, [900, 1900, 3000]), 0.3), (0.19, knock(rng, "table", 0.9, 1.0, 0.1), 0.6))


def ui_close(rng):
    return mix(0.27, (0, paper(rng, 0.19, [(0, 0), (0.03, 1), (0.1, 0.6), (0.19, 0)], 2000, 400, 0.6, [2800, 1700, 800]), 0.27), (0.14, knock(rng, "table", 0.72, 1.2, 0.1), 0.8))


def ui_confirm(rng):
    return mix(0.95, (0, bar(392.0, 0.10), 0.7), (0.085, bar(587.33, 0.13), 0.8), (0, knock(rng, "table", 1.0, 0.7, 0.2), 0.25))


def ui_refuse(rng):
    return mix(0.6, (0, present(knock(rng, "door", 1.7, 0.9, 0.2, 1400), 0.3)), (0.115, present(knock(rng, "door", 1.45, 1.0, 0.2, 1300), 0.3), 0.9))


def ui_error(rng):
    return mix(1.2, (0, bar(311.13, 0.13)), (0.0, bar(329.63, 0.11), 0.55), (0.16, bar(233.08, 0.17)), (0, knock(rng, "door", 1.0, 0.8, 0.1, 900), 0.4))


def turn_end(rng):
    lever = mix(0.5, (0, knock(rng, "table", 0.8, 1.0, 0.4)), (0.085, present(knock(rng, "door", 1.25, 1.2, 0.5, 2200), 0.4), 1.4), (0.085, drop(0.4, 170, 95, 0.03, 0.08), 0.5))
    return room(mix(1.5, (0, lever), (0.10, bell(293.66, 0.55, 1.4), 0.4)), rng, 0.7, 0.10)


def turn_month(rng):
    return mix(0.2, (0, paper(rng, 0.14, [(0, 0), (0.02, 0.7), (0.06, 1), (0.14, 0)], 2600, 600, 0.4, [1800, 3200]), 0.22), (0.10, knock(rng, "key", 0.62, 1.2, 0.2), 0.55))


def turn_done(rng):
    return room(mix(1.6, (0, bell(523.25, 0.42, 1.5), 0.6), (0.0, knock(rng, "table", 1.0, 0.8, 0.2), 0.3)), rng, 0.6, 0.10)


def state_stamp(rng):
    slap = low(noise(rng, 0.08), 1700) * np.exp(-clock(0.08) / 0.011)
    return room(mix(0.65,
        (0, modes(0.05, [(1500, 0.4, 0.008), (2300, 0.2, 0.005)]), 0.3),
        (0.070, drop(0.4, 190, 92, 0.018, 0.065), 0.8),
        (0.070, present(knock(rng, "desk", 1.15, 1.1, 0.5), 0.4), 1.3),
        (0.070, slap / np.abs(slap).max(), 0.7),
        (0.27, paper(rng, 0.13, [(0, 0), (0.03, 1), (0.13, 0)], 2400, 500, 0.3), 0.06)), rng, 0.35, 0.07)


def state_gavel(rng):
    return room(mix(1.0, (0, knock(rng, "gavel", 0.96, 1.25, 0.35)), (0, knock(rng, "desk", 0.9, 1.1, 0.1), 0.7), (0.29, knock(rng, "gavel", 1.0, 1.3, 0.35), 1.1), (0.29, knock(rng, "desk", 0.88, 1.2, 0.1), 0.8)), rng, 0.8, 0.20)


def state_coins(rng):
    at, parts = 0.0, []
    for i in range(7):
        parts.append((at, coin(rng, rng.uniform(1750, 2700), rng.uniform(0.05, 0.10)), rng.uniform(0.5, 1.0) * (1 - 0.07 * i)))
        at += rng.uniform(0.045, 0.10)
    parts.append((0.02, knock(rng, "table", 1.0, 0.8, 0.1), 0.5))
    return low(mix(at + 0.6, *parts), 4200, 1)


def state_paper(rng):
    first = paper(rng, 0.42, [(0, 0), (0.06, 0.5), (0.17, 1), (0.27, 0.45), (0.42, 0)], 2500, 800, 0.8, [1300, 2700, 1900])
    second = paper(rng, 0.30, [(0, 0), (0.05, 1), (0.16, 0.4), (0.30, 0)], 2100, 600, 0.9, [2600, 1500])
    return mix(0.95, (0, first), (0.40, second, 0.8), (0.60, knock(rng, "table", 0.7, 1.4, 0.0), 2.2))


def state_pen(rng):
    parts = []
    at = 0.0
    for long in (0.11, 0.07, 0.15, 0.09, 0.22):
        stroke = paper(rng, long, [(0, 0), (long * 0.3, 1), (long * 0.75, 0.7), (long, 0)], 3000, 1600, 0.25, [2200, 3400, 2600])
        parts.append((at, stroke, rng.uniform(0.6, 1.0)))
        at += long + rng.uniform(0.015, 0.05)
    return mix(at + 0.05, *parts)


def state_seal(rng):
    return room(mix(0.9, (0, drop(0.5, 190, 98, 0.03, 0.09), 0.6), (0, present(knock(rng, "desk", 1.0, 1.3, 0.25, 1500), 0.35)), (0.22, bell(440.0, 0.22, 0.6), 0.3)), rng, 0.5, 0.09)


def state_toll(rng):
    toll = bell(164.81, 1.3, 5.6, ((0.5, 0.18, 1.5), (1.0, 0.8, 1.0), (1.19, 0.5, 0.85), (1.51, 0.5, 0.75), (2.0, 0.9, 0.7), (2.67, 0.35, 0.4), (3.01, 0.3, 0.3), (4.1, 0.12, 0.18)))
    return room(mix(7.8, (0, toll), (2.1, toll, 0.8), (0, low(noise(rng, 0.2), 900) * np.exp(-clock(0.2) / 0.012), 0.12)), rng, 2.2, 0.28)


def map_select(rng):
    return mix(0.16, (0, knock(rng, "table", rng.uniform(1.08, 1.18), 0.9, 0.35)), (0.004, modes(0.12, [(1370, 0.7, 0.028), (2140, 0.3, 0.016)]), 0.35))


def map_zoom(rng):
    return paper(rng, 0.2, [(0, 0), (0.07, 1), (0.2, 0)], 1100, 60, 0.9, [600, 1200, 900])


def map_layer(rng):
    return mix(0.42, (0, paper(rng, 0.34, [(0, 0), (0.09, 0.8), (0.2, 1), (0.34, 0)], 2200, 500, 0.5, [1200, 2600, 1700]), 0.3), (0.30, knock(rng, "table", 0.95, 0.9, 0.1), 0.5))


def boom(rng, far=1.0):
    long = 1.9
    t = clock(long)
    air = low(noise(rng, long), 210 / far, 3)
    roll = np.interp(t, np.linspace(0, long, 16), rng.uniform(0.35, 1.0, 16))
    air *= (1 - np.exp(-t / 0.012)) * np.exp(-t / (0.34 * far)) * roll
    crack = band(noise(rng, 0.25), 420 / far, 0.8) * np.exp(-clock(0.25) / 0.035)
    rumble = band(noise(rng, 1.2), 330 / far, 0.8) * np.exp(-clock(1.2) / 0.22)
    return mix(long, (0, air / np.abs(air).max()), (0, drop(0.7, 130, 52, 0.05, 0.16), 0.6), (0.004, crack / np.abs(crack).max(), 0.7), (0.02, rumble / np.abs(rumble).max(), 0.5))


def war_guns(rng):
    parts, at = [], 0.0
    for i in range(6):
        parts.append((at, pan(boom(rng, rng.uniform(0.9, 1.5)), rng.uniform(-0.75, 0.75)), rng.uniform(0.35, 1.0)))
        at += rng.choice([0.16, 0.34, 0.62, 0.8]) * rng.uniform(0.85, 1.15)
    return room(mix(at + 2.0, *parts), rng, 2.0, 0.35, 0.9)


def war_siren(rng):
    long = 5.2
    f = 196 + 214 * curve(long, [(0, 0), (1.5, 0.92), (2.1, 1), (2.7, 1), (4.2, 0.45), (5.2, 0.1)])
    tone = glide(f, [(k, k ** -1.25) for k in range(1, 12)]) + 0.45 * glide(f * 1.5, [(k, k ** -1.4) for k in range(1, 8)])
    level = curve(long, [(0, 0), (0.7, 0.55), (1.6, 1), (3.1, 0.95), (4.4, 0.35), (5.2, 0)])
    return room(low(tone * level, 780, 1), rng, 2.4, 0.55, 0.9, 0.03, 0.55)


def war_drums(rng):
    def hit(level):
        skin = band(noise(rng, 0.3), 520, 0.7) * np.exp(-clock(0.3) / 0.030)
        return level * (modes(1.6, [(74, 0.8, 0.34), (111, 0.75, 0.26), (136, 0.5, 0.19), (168, 0.4, 0.13), (237, 0.7, 0.12), (318, 0.6, 0.09), (441, 0.45, 0.07), (605, 0.3, 0.05)], 0.002) + 0.6 * np.pad(skin / np.abs(skin).max(), (0, count(1.6) - len(skin))))
    parts = [(0, hit(0.8)), (0.42, hit(0.45)), (0.56, hit(0.55)), (0.84, hit(1.0))]
    return room(present(mix(2.6, *parts), 0.25), rng, 1.5, 0.22, 0.85)


def war_order(rng):
    parts, at = [], 0.0
    for long in ((1, 1, 3, 1), (3, 1, 1), (1, 3, 1, 1))[rng.integers(0, 3)]:
        parts += [(at, modes(0.05, [(980, 0.8, 0.007), (1660, 0.5, 0.005), (2700, 0.2, 0.003)])), (at + 0.045 * long, modes(0.05, [(820, 0.6, 0.007), (1390, 0.4, 0.005)]), 0.6)]
        t = clock(0.045 * long)
        parts.append((at, np.sin(2 * np.pi * 610 * t) * np.minimum(1, np.minimum(t, t[-1] - t) / 0.006), 0.16))
        at += 0.045 * long + 0.055
    return mix(at + 0.1, *parts)


def disaster_quake(rng):
    long = 3.6
    ground = low(noise(rng, long), 110, 3)
    shake = np.interp(clock(long), np.linspace(0, long, 60), rng.uniform(0.3, 1.0, 60))
    env = curve(long, [(0, 0), (0.5, 0.6), (1.2, 1), (2.2, 0.6), (3.6, 0)])
    stones = low(band(crackle(rng, long, 34, 2.0), 480, 0.7), 1500)
    glass = band(crackle(rng, long, 9, 2.0), 1900, 5)
    x = ground / ground.std() * shake * env + 0.55 * stones / stones.std() * env ** 2 + 0.12 * glass / glass.std() * env ** 2
    return room(x, rng, 1.2, 0.18, 0.9)


def disaster_storm(rng):
    long = 4.4
    gust = curve(long, [(0, 0), (0.8, 0.7), (1.5, 0.45), (2.3, 1), (3.2, 0.5), (4.4, 0)])
    left = swept(noise(rng, long), [300, 520, 380, 760, 430, 280], 0.55) * gust
    right = swept(noise(rng, long), [340, 460, 420, 690, 470, 300], 0.55) * gust
    rain = high(low(noise(rng, long), 3800, 1), 1200, 1) * gust
    roll = boom(rng, 1.25)
    x = np.stack([left / left.std(), right / right.std()]) + 0.14 * dsp.wide(rain / rain.std())
    return room(mix(long + 0.4, (0, x, 0.30), (1.55, dsp.wide(roll), 2.0), (2.05, dsp.wide(boom(rng, 1.5)), 1.4)), rng, 1.6, 0.18, 0.9)


def disaster_fire(rng):
    long = 3.2
    env = curve(long, [(0, 0), (0.4, 0.8), (1.6, 1), (3.2, 0)])
    roar = low(noise(rng, long), 210) * np.interp(clock(long), np.linspace(0, long, 26), rng.uniform(0.5, 1, 26))
    snaps = band(crackle(rng, long, 55, 1.7), 1500, 0.6)
    small = band(crackle(rng, long, 240, 2.4), 2900, 0.7)
    return room((roar / roar.std() + 0.75 * snaps / snaps.std() + 0.2 * small / small.std()) * env, rng, 0.5, 0.08)


def disaster_flood(rng):
    long = 3.6
    env = curve(long, [(0, 0), (0.9, 0.8), (1.9, 1), (3.6, 0)])
    parts = [(0, dsp.wide(swept(noise(rng, long), [240, 420, 620, 380], 0.9) * env), 1.1)]
    for _ in range(70):
        f = rng.uniform(320, 1150)
        d = rng.uniform(0.012, 0.045)
        t = clock(d * 6)
        drip = np.sin(2 * np.pi * (f * t + f * 1.6 * t * t)) * np.exp(-t / d) * np.minimum(1, t / 0.003)
        at = rng.uniform(0.1, long - 0.4)
        parts.append((at, pan(drip, rng.uniform(-0.8, 0.8)), rng.uniform(0.03, 0.16) * np.interp(at / long, [0, 0.5, 1], [0.4, 1, 0.3])))
    return room(mix(long, *parts), rng, 0.9, 0.15, 0.8)


def disaster_plague(rng):
    toll = low(bell(233.08, 0.7, 3.4, ((0.5, 0.15, 1.4), (1.0, 1.0, 1.0), (1.19, 0.6, 0.8), (1.51, 0.4, 0.6), (2.0, 0.6, 0.5), (2.67, 0.2, 0.3))), 1200, 1)
    beat = mix(0.6, (0, drop(0.3, 72, 46, 0.03, 0.06)), (0.19, drop(0.3, 66, 42, 0.03, 0.07), 0.7))
    return room(mix(3.6, (0, toll, 0.9), (0.62, present(beat, 0.35), 0.8), (1.55, present(beat, 0.35), 0.65)), rng, 1.4, 0.25, 0.85)


def exchange_bell(rng):
    parts = []
    for i in range(7):
        parts.append((0.105 * i + rng.uniform(0, 0.008), bell(698.46, 0.42, 1.5), (0.55 + 0.45 * min(1, i / 3)) * rng.uniform(0.9, 1.0)))
    return room(low(mix(2.1, *parts), 3600, 1), rng, 0.9, 0.12)


def exchange_crash(rng):
    parts = []
    for i in range(4):
        parts.append((0.17 * i + 0.05 * i * i, bell(466.16 * 2 ** (-i * 1.5 / 12), 0.5, 1.6), 1 - 0.12 * i))
    tape = band(crackle(rng, 1.4, 38, 3.0), 1700, 1.2) * curve(1.4, [(0, 1), (1.0, 0.7), (1.4, 0)])
    return room(low(mix(3.0, *parts, (0, tape / np.abs(tape).max(), 0.35), (1.25, drop(1.0, 92, 44, 0.12, 0.3), 1.0)), 3200, 1), rng, 1.1, 0.16)


def matter_minister(rng):
    return room(mix(0.9, (0, present(knock(rng, "door", 1.5, 1.0, 0.35, 2000), 0.35), 0.8), (0.17, present(knock(rng, "door", 1.54, 1.0, 0.35, 2000), 0.35), 0.9), (0.36, present(knock(rng, "door", 1.47, 1.1, 0.35, 2000), 0.35))), rng, 0.45, 0.14)


def matter_crisis(rng):
    def ring(long):
        parts = []
        for i in range(int(long * 21)):
            gong = [(1046, 1.0, 0.16), (1568, 0.4, 0.09), (2350, 0.18, 0.05)] if i % 2 else [(1244, 1.0, 0.15), (1890, 0.4, 0.08), (2800, 0.15, 0.04)]
            parts.append((i / 21, modes(0.5, gong)))
        return mix(long + 0.6, *parts)
    return room(low(mix(1.8, (0, ring(0.42)), (0.66, ring(0.42))), 2600, 1), rng, 0.4, 0.10)


def matter_battle(rng):
    def note(at, f, long, level):
        return (at, brass(f, long, 0.035, 0.12, 0.9), level)
    return room(mix(1.4, note(0, 261.63, 0.17, 0.75), note(0.18, 349.23, 0.17, 0.85), note(0.36, 523.25, 0.62, 1.0)), rng, 1.3, 0.35, 0.85, 0.02, 0.7)


def matter_offer(rng):
    slide = paper(rng, 0.5, [(0, 0), (0.12, 0.8), (0.36, 1), (0.5, 0)], 1900, 300, 0.8, [1100, 1700, 1300])
    return mix(1.2, (0, slide, 0.30), (0.47, knock(rng, "table", 0.8, 1.0, 0.1), 0.6), (0.66, coin(rng, 2350, 0.12), 0.42), (0.78, coin(rng, 2520, 0.09), 0.25))


def matter_threat(rng):
    t = clock(2.6)
    wire = sum(k ** -0.55 * np.sin(2 * np.pi * 82.41 * k * np.sqrt(1 + 0.0004 * k * k) * t) * np.exp(-t * (0.9 + 0.35 * k)) for k in range(1, 15))
    other = sum(k ** -0.55 * np.sin(2 * np.pi * 87.31 * k * np.sqrt(1 + 0.0004 * k * k) * t) * np.exp(-t * (1.0 + 0.4 * k)) for k in range(1, 15))
    tick = lambda p: modes(0.05, [(1150 * p, 0.8, 0.008), (1840 * p, 0.4, 0.005)])
    return room(mix(2.6, (0, wire * (1 - np.exp(-t / 0.004))), (0.02, other * (1 - np.exp(-t / 0.004)), 0.6), (0.7, tick(1.0), 0.35), (1.2, tick(0.88), 0.35)), rng, 1.0, 0.16, 0.85)


def matter_bill(rng):
    folder = paper(rng, 0.2, [(0, 0), (0.05, 1), (0.2, 0)], 1900, 400, 0.9)
    return room(mix(0.85, (0, folder, 0.22), (0.14, knock(rng, "desk", 0.95, 1.2, 0.35, 1600), 1.0), (0.46, modes(0.06, [(1420, 0.9, 0.009), (2260, 0.4, 0.006)]), 0.4), (0.53, modes(0.06, [(1180, 0.9, 0.010), (1930, 0.4, 0.006)]), 0.45)), rng, 0.35, 0.07)


def matter_coalition(rng):
    return room(mix(2.3, (0, bar(329.63, 0.24), 0.9), (0.15, bar(440.0, 0.24), 0.9), (0.30, bar(415.30, 0.30))), rng, 0.6, 0.12)


def matter_congress(rng):
    def swing(level):
        return level * bell(784.0, 0.32, 1.1, ((1.0, 1.0, 1.0), (1.98, 0.5, 0.5), (2.76, 0.25, 0.3), (4.07, 0.1, 0.18)))
    return room(low(mix(1.7, (0, swing(0.8)), (0.21, swing(0.6)), (0.42, swing(1.0)), (0.63, swing(0.7))), 3000, 1), rng, 1.1, 0.2)


def matter_strike(rng):
    long = 1.35
    f = 1 - 0.035 * np.exp(-clock(long) / 0.09)
    tone = sum(glide(b * f, [(1, 1), (2, 0.3), (3, 0.13)]) for b in (311.13, 392.0, 466.16))
    env = curve(long, [(0, 0), (0.1, 0.85), (0.3, 1), (1.05, 0.92), (1.35, 0)])
    steam = band(noise(rng, long), 1300, 0.7)
    return room(low((tone / 3 + 0.16 * steam / steam.std()) * env, 1500, 1), rng, 1.6, 0.4, 0.9, 0.025, 0.6)


def matter_general(rng):
    def stroke(level):
        wires = high(low(noise(rng, 0.2), 4200, 1), 1100, 1) * np.exp(-clock(0.2) / 0.026)
        return level * (modes(0.3, [(212, 1.0, 0.045), (334, 0.7, 0.032), (478, 0.4, 0.02)]) + 0.8 * np.pad(wires / np.abs(wires).max(), (0, count(0.3) - len(wires))))
    at, parts = 0.0, []
    for step, level in ((0, 0.75), (0.21, 0.35), (0.075, 0.42), (0.075, 0.5), (0.075, 1.0)):
        at += step
        parts.append((at, stroke(level)))
    return room(mix(0.95, *parts), rng, 0.6, 0.15)


def matter_court(rng):
    return room(mix(1.9, *[(0.46 * i, present(knock(rng, "staff", 1.45, 1.0, 0.45, 1900), 0.45), 0.85 + 0.08 * i) for i in range(3)]), rng, 1.5, 0.32, 0.85)


def matter_foreign(rng):
    parts = [(0, brass(233.08, 0.42, 0.06, 0.2, 0.5), 0.9), (0.36, brass(349.23, 0.95, 0.08, 0.5, 0.6), 1.0), (0.36, brass(293.66, 0.95, 0.09, 0.5, 0.4), 0.5)]
    return room(mix(1.5, *parts), rng, 1.5, 0.26, 0.8)


def matter_press(rng):
    at, parts = 0.0, []
    for step in (0, 0.105, 0.085, 0.13, 0.08, 0.10):
        at += step
        parts.append((at, mix(0.12, (0, knock(rng, "key", rng.uniform(0.8, 0.95), 1.3, 0.7, 2600)), (0.002, knock(rng, "table", rng.uniform(0.9, 1.1), 0.7, 0.2), 0.8)), rng.uniform(0.75, 1.0)))
    parts.append((at + 0.16, bell(1318.5, 0.26, 1.0, ((1.0, 1.0, 1.0), (2.4, 0.25, 0.3))), 0.42))
    return room(mix(at + 1.3, *parts), rng, 0.35, 0.08)


def endless(rng, seconds, weight):
    n = count(seconds)
    f = np.fft.rfftfreq(n, 1 / RATE)
    bins = weight(np.maximum(f, 1.0)) * np.exp(2j * np.pi * rng.random(len(f)))
    bins[0] = 0
    x = np.fft.irfft(bins, n)
    return x / x.std()


def swell(rng, seconds, turns, depth):
    t = clock(seconds) / seconds
    return 1 + depth * sum(np.sin(2 * np.pi * (k * t + rng.random())) for k in turns) / len(turns)


def hill(centre, width):
    return lambda f: np.exp(-0.5 * (np.log2(f / centre) / width) ** 2) / np.sqrt(f)


def ambience_wind(rng):
    long = 36.0
    sides = []
    shared = [swell(rng, long, (1, 3, 5), 0.8), swell(rng, long, (2, 3, 7), 0.9), swell(rng, long, (2, 5, 9), 1.0)]
    for _ in range(2):
        sides.append(sum(endless(rng, long, hill(c, 0.55)) * s * a for c, s, a in zip((190, 380, 720), shared, (1.0, 0.6, 0.25))))
    return np.stack(sides)


def ambience_town(rng):
    long = 36.0
    n = count(long)
    sides = [endless(rng, long, hill(130, 1.0)) * swell(rng, long, (2, 5), 0.3) + 0.35 * endless(rng, long, hill(620, 0.8)) * swell(rng, long, (3, 4, 7), 0.6) for _ in range(2)]
    out = np.stack(sides)
    for _ in range(11):
        width = count(rng.uniform(3.5, 6.0))
        pass_by = endless(rng, width / RATE, hill(rng.uniform(170, 330), 0.7))[:width] * np.hanning(width) ** 1.5
        at = (rng.integers(0, n) + np.arange(width)) % n
        out[:, at] += rng.uniform(0.4, 1.0) * pan(pass_by, rng.uniform(-0.8, 0.8))
    return out


CUES = {
    "ui.hover": (ui_hover, "touch", 3),
    "ui.press": (ui_press, "interface", 4),
    "ui.tab": (ui_tab, "interface", 3),
    "ui.toggle": (ui_toggle, "interface", 2),
    "ui.open": (ui_open, "interface", 3),
    "ui.close": (ui_close, "interface", 3),
    "ui.confirm": (ui_confirm, "interface", 1),
    "ui.refuse": (ui_refuse, "interface", 2),
    "ui.error": (ui_error, "interface", 1),
    "map.select": (map_select, "map", 4),
    "map.zoom": (map_zoom, "map", 3),
    "map.layer": (map_layer, "map", 2),
    "turn.end": (turn_end, "turn", 1),
    "turn.month": (turn_month, "turn", 4),
    "turn.done": (turn_done, "turn", 1),
    "state.stamp": (state_stamp, "state", 2),
    "state.gavel": (state_gavel, "state", 2),
    "state.coins": (state_coins, "state", 3),
    "state.paper": (state_paper, "state", 3),
    "state.pen": (state_pen, "state", 3),
    "state.seal": (state_seal, "state", 2),
    "state.toll": (state_toll, "state", 1),
    "war.guns": (war_guns, "war", 3),
    "war.siren": (war_siren, "war", 1),
    "war.drums": (war_drums, "war", 1),
    "war.order": (war_order, "war", 1),
    "disaster.quake": (disaster_quake, "disaster", 1),
    "disaster.storm": (disaster_storm, "disaster", 1),
    "disaster.fire": (disaster_fire, "disaster", 1),
    "disaster.flood": (disaster_flood, "disaster", 1),
    "disaster.plague": (disaster_plague, "disaster", 1),
    "exchange.bell": (exchange_bell, "exchange", 1),
    "exchange.crash": (exchange_crash, "exchange", 1),
    "matter.minister": (matter_minister, "matter", 1),
    "matter.crisis": (matter_crisis, "matter", 1),
    "matter.battle": (matter_battle, "matter", 1),
    "matter.offer": (matter_offer, "matter", 1),
    "matter.threat": (matter_threat, "matter", 1),
    "matter.bill": (matter_bill, "matter", 1),
    "matter.coalition": (matter_coalition, "matter", 1),
    "matter.congress": (matter_congress, "matter", 1),
    "matter.strike": (matter_strike, "matter", 1),
    "matter.general": (matter_general, "matter", 1),
    "matter.court": (matter_court, "matter", 1),
    "matter.foreign": (matter_foreign, "matter", 1),
    "matter.press": (matter_press, "matter", 1),
    "ambience.wind": (ambience_wind, "ambience", 1),
    "ambience.town": (ambience_town, "ambience", 1),
}


def render(cue):
    recipe, family, variants = CUES[cue]
    for i in range(variants):
        name = cue if variants == 1 else f"{cue}.{i + 1}"
        x = recipe(dsp.seed(name))
        if family == "ambience":
            x = dsp.levelled(x, LEVELS[family], -6.0, dsp.integrated)
        else:
            x = faded(dsp.trimmed(high(x, 32)), 0.0008, min(0.03, 0.3 * x.shape[-1] / RATE))
            x = dsp.silent_ends(dsp.levelled(x, LEVELS[family]))
        folder = OUT / cue.split(".")[0]
        folder.mkdir(parents=True, exist_ok=True)
        dsp.encode(x, folder / (name.split(".", 1)[1].replace(".", "_") + ".ogg"), 5.0)


if __name__ == "__main__":
    want = sys.argv[1:]
    for cue in CUES:
        if not want or any(cue.startswith(w) for w in want):
            render(cue)
            print("rendered", cue, flush=True)
