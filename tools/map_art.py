import math, sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as nd
from map_common import *

S = 4


class Sheet:
    def __init__(self, size, seed):
        self.n = size * S
        self.size = size
        self.rng = np.random.default_rng(seed)
        self.ink = Image.new("L", (self.n, self.n))
        self.fill = Image.new("L", (self.n, self.n))
        self.wash = Image.new("L", (self.n, self.n))

    def px(self, pts):
        return np.asarray(pts, float) * self.n

    def wobble(self, pts, amount):
        p = np.asarray(pts, float)
        d = np.r_[0, np.cumsum(np.hypot(*np.diff(p, axis=0).T))]
        if d[-1] == 0:
            return p
        t = np.linspace(0, d[-1], max(8, int(d[-1] * 160)))
        q = np.c_[np.interp(t, d, p[:, 0]), np.interp(t, d, p[:, 1])]
        k = max(4, int(d[-1] * 16))
        noise = np.array([np.interp(np.linspace(0, k, len(t)), np.arange(k + 1), self.rng.normal(0, 1, k + 1)) for _ in range(2)]).T
        return q + nd.uniform_filter1d(noise, 7, axis=0) * amount

    def body(self, polygon):
        q = [tuple(v) for v in self.px(polygon)]
        ImageDraw.Draw(self.ink).polygon(q, fill=0)
        ImageDraw.Draw(self.wash).polygon(q, fill=0)
        ImageDraw.Draw(self.fill).polygon(q, fill=255)

    def tint(self, polygon, value=255):
        ImageDraw.Draw(self.wash).polygon([tuple(v) for v in self.px(polygon)], fill=value)

    def solid(self, polygon):
        ImageDraw.Draw(self.ink).polygon([tuple(v) for v in self.px(polygon)], fill=255)

    def stroke(self, pts, width=.01, taper=(.4, .3), wobble=.0025):
        p = self.px(self.wobble(pts, wobble))
        d = np.r_[0, np.cumsum(np.hypot(*np.diff(p, axis=0).T))]
        t = np.linspace(0, 1, max(2, int(d[-1] / 1.5)))
        x, y = np.interp(t * d[-1], d, p[:, 0]), np.interp(t * d[-1], d, p[:, 1])
        w = width * self.n / 2 * np.clip(np.minimum(taper[0] + (1 - taper[0]) * t / .3, taper[1] + (1 - taper[1]) * (1 - t) / .4), 0, 1)
        w *= 1 + .18 * np.interp(t, np.linspace(0, 1, 9), self.rng.normal(0, 1, 9))
        draw = ImageDraw.Draw(self.ink)
        for a, b, r in zip(x, y, w):
            draw.ellipse((a - r, b - r, a + r, b + r), fill=255)

    def result(self):
        f = lambda im: np.asarray(im.resize((self.size, self.size), Image.BOX))
        return np.dstack([f(self.ink), f(self.fill), nd.gaussian_filter(f(self.wash).astype(float), 1.5).astype(np.uint8)])


def spline(pts, closed=False, n=14):
    p = np.asarray(pts, float)
    q = np.vstack([p[-1:], p, p[:2]]) if closed else np.vstack([2 * p[:1] - p[1:2], p, 2 * p[-1:] - p[-2:-1]])
    out = []
    t = np.linspace(0, 1, n, endpoint=False)[:, None]
    for a, b, c, d in zip(q, q[1:], q[2:], q[3:]):
        out.append(.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3))
    return np.vstack(out + [p[:1] if closed else p[-1:]])


def jag(rng, a, b, n, amount):
    t = np.linspace(0, 1, n + 1)
    p = np.outer(1 - t, a) + np.outer(t, b)
    p[1:-1] += rng.normal(0, amount, (n - 1, 2)) * [1, .7]
    return p


def mountain(i):
    s = Sheet(256, 100 + i)
    r = s.rng
    base = .84
    peaks = [(.5 + r.uniform(-.05, .05), .16 + r.uniform(0, .07))]
    if i % 2:
        side = r.choice([-1, 1])
        peaks.insert(0, (.5 + side * r.uniform(.17, .22), .36 + r.uniform(0, .08)))
    for px, py in peaks:
        spread = (base - py) * r.uniform(.52, .62)
        left, right = (max(.03, px - spread), base + r.uniform(-.01, .02)), (min(.97, px + spread * 1.05), base + r.uniform(-.01, .02))
        up, down = jag(r, left, (px, py), 6, .012), jag(r, (px, py), right, 7, .014)
        ridge = [(px, py)]
        y = py
        while y < base - .1:
            y += r.uniform(.06, .1)
            ridge.append((px + (.05 if len(ridge) % 2 else -.012) * r.uniform(.6, 1.3) + (y - py) * .1, y))
        ridge = np.array(ridge)
        s.body(np.vstack([up, down[1:], [(px, base + .03)]]))
        s.tint(np.vstack([ridge, [(px + .08, base)], down[::-1]]))
        s.stroke(up, .011, (.3, .8))
        s.stroke(down, .017, (.8, .4))
        s.stroke(ridge, .009, (.8, .1))
        for t in np.arange(.1, .97, .075):
            j = t * (len(down) - 1)
            a = down[int(j)] + (down[min(int(j) + 1, len(down) - 1)] - down[int(j)]) * (j % 1)
            ln = r.uniform(.1, .2) * (1.1 - .55 * t) + .03
            s.stroke([a, a + np.array([-.42, .9]) * ln + r.normal(0, .004, 2)], .0075, (1, .1))
        for q in ridge[1:-1]:
            s.stroke([q, q + np.array([.35, .85]) * r.uniform(.06, .13)], .007, (1, .1))
        for t in r.uniform(.25, .85, 3):
            a = np.array(left) * (1 - t) + np.array((px, py)) * t + [.03, .03]
            s.stroke([a, a + np.array([.1, .72]) * r.uniform(.04, .09)], .006, (.6, .1))
    return s.result()


def hill(i):
    s = Sheet(256, 200 + i)
    for cx, w, h in ([(.34, .5, .2), (.64, .62, .28)] if i % 2 else [(.5, .8, .3)]):
        x = np.linspace(cx - w / 2, cx + w / 2, 24)
        p = np.c_[x, .72 - h * np.sin(np.linspace(0, np.pi, 24)).clip(0) ** .8]
        s.body(np.vstack([p, [(cx, .75)]]))
        s.tint(np.vstack([p[13:], [(cx + .05, .72)]]))
        s.stroke(p, .012, (.3, .3))
        for t in range(14, 23):
            s.stroke([p[t], p[t] + np.array([-.3, .8]) * (.035 + .08 * math.sin((t - 12) / 12 * np.pi))], .0065, (1, .1))
    return s.result()


def dune(i):
    s = Sheet(256, 300 + i)
    r = s.rng
    for k in range(3):
        cx, cy, w = .3 + .2 * k + r.uniform(-.05, .05), .4 + .16 * (k % 2) + r.uniform(-.05, .05), r.uniform(.3, .42)
        t = np.linspace(0, 1, 20)
        p = np.c_[cx - w / 2 + w * t, cy - .06 * np.sin(t * np.pi).clip(0) ** 1.5 + .03 * t]
        s.stroke(p, .009, (.1, .1))
        for j in range(9, 18, 2):
            s.stroke([p[j], p[j] + [-.03, .035]], .005, (1, .1))
    return s.result()


def conifer(s, x, y, h):
    s.body([(x, y - h), (x - h * .27, y - h * .08), (x + h * .27, y - h * .08)])
    s.tint([(x, y - h), (x + h * .02, y - h * .08), (x + h * .27, y - h * .08)])
    s.stroke([(x, y - h * .1), (x, y)], .012, (1, .8))
    left, right, n = [(x, y - h)], [(x, y - h)], 5
    for k in range(1, n + 1):
        yy, ww = y - h + h * .92 * k / n, h * .29 * k / n
        left += [(x - ww, yy), (x - ww * .55, yy - h * .015)]
        right += [(x + ww, yy), (x + ww * .55, yy - h * .015)]
    s.stroke(left[:-1], .008, (.8, .8), .0015)
    s.stroke(right[:-1], .011, (.8, .8), .0015)
    for k in range(2, n + 1):
        yy = y - h + h * .92 * k / n
        for q in np.linspace(.15, .8, 3):
            s.stroke([(x + h * .27 * k / n * q, yy), (x + h * .27 * k / n * q * .8, yy - h * .1)], .006, (.8, .2), .001)
    s.stroke([left[-2], (x, y - h * .06), right[-2]], .008, (.8, .8), .0015)


def leafy(s, x, y, h):
    r = s.rng
    a = np.linspace(0, 2 * np.pi, 9)[:-1] + r.uniform(0, .5)
    core = np.c_[x + np.cos(a) * h * .27, y - h * .62 + np.sin(a) * h * .25]
    rim = []
    for p, q in zip(core, np.roll(core, -1, 0)):
        m, half = (p + q) / 2, (q - p) / 2
        out = np.array([half[1], -half[0]]) * r.uniform(.8, 1.1)
        rim += [m - half * math.cos(t) + out * math.sin(t) for t in np.linspace(.15, np.pi - .15, 9)]
    rim = np.array(rim + rim[:1])
    s.stroke([(x, y - h * .36), (x - h * .01, y)], .015, (1, .9))
    s.body(rim)
    s.tint(rim[(rim[:, 0] > x - h * .02)])
    s.stroke(rim, .0095, (.8, .8), .001)
    for _ in range(7):
        q = np.array([x + r.uniform(.02, .26) * h, y - h * r.uniform(.42, .78)])
        s.stroke(spline([q, q + [h * .04, h * .035], q + [h * .09, 0]], False, 6), .006, (.4, .2), .001)


def palm(s, x, y, h):
    r = s.rng
    lean = r.uniform(-.12, .12) * h
    top = np.array([x + lean, y - h * .78])
    s.stroke(spline([(x, y), (x + lean * .3, y - h * .4), top]), .014, (1, .7))
    for a in np.radians([-160, -125, -90, -55, -20, 10, 190]):
        tip = top + np.array([math.cos(a), math.sin(a) * .7]) * h * .36 + [0, h * .09]
        leaf = spline([top, (top + tip) / 2 - [0, h * .07], tip], False, 8)
        s.stroke(leaf, .011, (1, .1), .001)
        for q in leaf[4::3]:
            s.stroke([q, q + [r.uniform(-.02, .02) * h, h * .07]], .005, (1, .1), .001)


def grove(kind, i):
    s = Sheet(256, 400 + i + 10 * kind)
    spots = [[(.5, .86, .72)], [(.3, .74, .52), (.68, .78, .56), (.48, .92, .6)], [(.34, .84, .62), (.68, .9, .66)], [(.24, .7, .42), (.55, .68, .46), (.8, .76, .42), (.38, .9, .5), (.66, .93, .5)]][i % 4]
    for x, y, h in spots:
        (conifer, leafy, palm)[kind](s, x, y, h)
    return s.result()


def wave(i):
    s = Sheet(256, 500 + i)
    r = s.rng
    for k in range(2 + i % 3):
        cx, cy, w = .5 + r.uniform(-.18, .18), .3 + .17 * k + r.uniform(-.02, .02), r.uniform(.4, .66)
        t = np.linspace(0, 1, 40)
        s.stroke(np.c_[cx - w / 2 + w * t, cy - .024 * np.abs(np.sin(t * np.pi * 3)) ** .7], .008, (.1, .1), .001)
    return s.result()


def foam(s, a, b, y):
    r = s.rng
    for k in range(4):
        x0, x1 = a + r.uniform(0, .08) + .03 * k, b - r.uniform(0, .08) - .04 * k
        t = np.linspace(0, 1, 70)
        s.stroke(np.c_[x0 + (x1 - x0) * t, y + .028 * k - .012 * np.abs(np.sin(t * np.pi * (8 - k)))], .0065, (.1, .1), .001)


def ship():
    s = Sheet(512, 600)
    hull = np.vstack([spline([(.17, .6), (.2, .69), (.28, .77), (.5, .8), (.7, .77), (.8, .67), (.86, .52)]), [(.76, .55), (.74, .62), (.42, .64), (.3, .62), (.28, .56), (.17, .54)]])
    masts = [(.33, .24, .6), (.52, .1, .63), (.68, .22, .62)]
    for x, top, foot in masts:
        s.stroke([(x, foot), (x, top)], .009, (1, .7), .001)
    s.stroke([(.83, .55), (.97, .4)], .009, (1, .5), .001)
    for x, a, b, w in [(.33, .28, .4, .1), (.33, .42, .56, .13), (.52, .14, .27, .1), (.52, .29, .43, .14), (.52, .45, .6, .17), (.68, .26, .38, .1), (.68, .4, .56, .13)]:
        right = spline([(x + w, a), (x + w + .045, (a + b) / 2), (x + w * 1.05, b)], False, 8)
        left = spline([(x - w * .95, b), (x - w * .8 + .045, (a + b) / 2), (x - w * .85, a)], False, 8)
        shape = np.vstack([[(x - w * .85, a)], right, spline([(x + w * 1.05, b), (x + .02, b + .022), (x - w * .95, b)], False, 8), left])
        s.body(shape)
        s.tint(np.vstack([right, [(x + w * .5, b), (x + w * .45, a)]]))
        s.stroke(np.vstack([shape, shape[:1]]), .0065, (.9, .9), .0012)
        for q in np.linspace(.35, .85, 4):
            s.stroke(spline([(x + w * q, a + .012), (x + w * q + .035, (a + b) / 2), (x + w * q, b - .005)], False, 6), .0035, (.5, .2), .001)
    for x, top, foot in masts:
        s.solid([(x, top - .035), (x + .075, top - .02), (x + .05, top - .01), (x + .07, top + .004), (x, top)])
    s.stroke(spline([(.97, .41), (.88, .43), (.7, .24)], False, 8), .0035, (1, 1), .001)
    s.stroke([(.68, .24), (.52, .12)], .003, (1, 1), .001)
    s.stroke([(.33, .26), (.18, .54)], .003, (1, 1), .001)
    s.body(hull)
    s.tint(np.vstack([hull[25:], hull[:1]]), 160)
    s.stroke(np.vstack([hull, hull[:1]]), .009, (1, 1), .0012)
    for k, y in enumerate((.665, .7, .735)):
        s.stroke(spline([(.215 + .025 * k, y - .005), (.5, y + .018), (.79 - .035 * k, y - .012)], False, 10), .004, (.6, .6), .001)
    for x in np.linspace(.32, .7, 7):
        s.solid([(x, .69), (x + .014, .69), (x + .014, .704), (x, .704)])
    foam(s, .1, .9, .8)
    return s.result()


def serpent():
    s = Sheet(512, 700)
    water = .74
    for cx, w, h, th in ((.78, .15, .24, .035), (.55, .2, .34, .05)):
        a = np.linspace(np.pi, 0, 26)
        outer = np.c_[cx + np.cos(a) * w / 1.25, water - np.sin(a) * h]
        inner = np.c_[cx + np.cos(a) * (w / 1.25 - th), water - np.sin(a) * (h - th * 1.5)]
        s.body(np.vstack([outer, inner[::-1]]))
        s.tint(np.vstack([outer[13:], inner[13:][::-1]]))
        s.stroke(outer, .009, (.8, .8), .001)
        s.stroke(inner, .007, (.8, .8), .001)
        for o, q in zip(outer[2:-2:2], inner[2:-2:2]):
            s.stroke(spline([o, (o + q) / 2 + [.012, 0], q], False, 5), .0045, (.8, .3), .0008)
        for k in range(4, 22, 3):
            d = outer[k] - np.array([cx, water])
            s.stroke([outer[k - 1], outer[k] + d / np.hypot(*d) * .03, outer[k + 1]], .005, (.8, .8), .0008)
    outer = spline([(.36, water), (.33, .55), (.3, .4), (.22, .3), (.12, .3)])
    inner = spline([(.27, water), (.245, .56), (.225, .45), (.185, .385), (.13, .372)])
    s.body(np.vstack([outer, inner[::-1]]))
    s.tint(np.vstack([outer, ((outer + inner) / 2)[::-1]]))
    s.stroke(outer, .009, (.9, .9), .001)
    s.stroke(inner, .008, (.9, .9), .001)
    for k in range(4, len(outer) - 14, 5):
        s.stroke([outer[k], outer[k] * .35 + inner[k] * .65], .0045, (.8, .2), .001)
        s.stroke([outer[k - 2], outer[k] + [.032, -.018], outer[k + 2]], .005, (.8, .8), .0008)
    head = spline([(.22, .29), (.16, .245), (.09, .27), (.025, .33), (.03, .352), (.085, .35), (.07, .385), (.045, .4), (.1, .415), (.17, .39)])
    s.body(head)
    s.stroke(head, .009, (.9, .9), .001)
    s.solid([(.128, .29), (.143, .285), (.15, .296), (.135, .302)])
    s.stroke(spline([(.17, .255), (.21, .2), (.2, .14)], False, 8), .007, (1, .1), .001)
    s.stroke(spline([(.2, .27), (.26, .24), (.27, .18)], False, 8), .007, (1, .1), .001)
    s.stroke(spline([(.94, water), (.955, .62), (.93, .54)], False, 8), .012, (1, .5), .001)
    s.stroke([(.93, .55), (.89, .5), (.93, .53), (.975, .49), (.935, .55)], .007, (.9, .9), .001)
    foam(s, .06, .98, water + .01)
    return s.result()


def whale():
    s = Sheet(512, 800)
    back = spline([(.1, .62), (.13, .5), (.24, .4), (.42, .36), (.6, .43), (.75, .56), (.84, .56), (.88, .46)])
    tail = np.vstack([spline([(.88, .46), (.83, .38), (.76, .37)], False, 6), spline([(.8, .4), (.89, .42), (.955, .35)], False, 6), spline([(.99, .33), (.97, .43), (.92, .49)], False, 6)])
    belly = spline([(.92, .49), (.88, .64), (.74, .74), (.5, .78), (.24, .76), (.1, .62)])
    s.body(np.vstack([back, tail, belly]))
    s.tint(np.vstack([spline([(.13, .6), (.4, .6), (.66, .64), (.9, .52)]), belly]))
    for q in (back, tail, belly):
        s.stroke(q, .0095, (.9, .9), .001)
    s.stroke(spline([(.1, .62), (.2, .625), (.29, .58)], False, 8), .007, (1, .2), .001)
    s.solid([(.31, .532), (.324, .528), (.328, .54), (.314, .545)])
    fin = spline([(.4, .68), (.46, .81), (.55, .86), (.53, .74), (.5, .67)])
    s.body(fin)
    s.stroke(fin, .008, (.8, .8), .001)
    for k in range(8):
        s.stroke(spline([(.15 + .03 * k, .665 + .005 * k), (.2 + .04 * k, .715 + .004 * k), (.3 + .045 * k, .74 + .002 * k)], False, 8), .0045, (.4, .1), .001)
    for k in range(12):
        x = .3 + .038 * k
        y = np.interp(x, back[:70, 0], back[:70, 1])
        s.stroke([(x, y + .018), (x + .02, y + .055)], .0045, (1, .1), .001)
    for d in (-1, -.4, .4, 1):
        s.stroke(spline([(.3, .37), (.3 + d * .04, .24), (.3 + d * .12, .2), (.3 + d * .15, .27)], False, 8), .007, (.8, .1), .0015)
    foam(s, .04, .96, .8)
    return s.result()


def octopus():
    s = Sheet(512, 850)
    for k, (a, l) in enumerate(((-2.75, .42), (-2.2, .4), (-.95, .4), (-.4, .42), (2.7, .36), (.45, .36))):
        root, d = np.array([.5, .56]), np.array([math.cos(a), math.sin(a)])
        n = np.array([-d[1], d[0]]) * (1 if k % 2 else -1)
        c = spline([root, root + d * l * .4 + n * .05, root + d * l * .75 - n * .05, root + d * l + n * .02, root + d * l * .93 + n * .09, root + d * l * .84 + n * .05], False, 12)
        w = np.linspace(.042, .006, len(c))[:, None]
        t = np.gradient(c, axis=0)
        t /= np.maximum(np.hypot(*t.T), 1e-6)[:, None]
        m = np.c_[-t[:, 1], t[:, 0]]
        s.body(np.vstack([c + m * w, (c - m * w)[::-1]]))
        s.tint(np.vstack([c, (c - m * w)[::-1]]))
        s.stroke(c + m * w, .0075, (.9, .5), .001)
        s.stroke(c - m * w, .0075, (.9, .5), .001)
        for j in range(8, len(c) - 12, 4):
            q = c[j] + m[j] * w[j] * .45
            s.stroke([q, q + t[j] * .006], .009, (1, 1), .0002)
    head = spline([(.36, .58), (.33, .42), (.38, .24), (.5, .16), (.62, .24), (.67, .42), (.64, .58), (.5, .66)], True)
    s.body(head)
    s.tint(head[head[:, 0] > .54])
    s.stroke(head, .01, (.9, .9), .001)
    ring = lambda x, y, a, b: np.c_[x + np.cos(np.linspace(0, 6.3, 20)) * a, y + np.sin(np.linspace(0, 6.3, 20)) * b]
    for x in (.42, .58):
        s.stroke(ring(x, .48, .035, .03), .007, (1, 1), .0005)
        s.solid(ring(x, .485, .014, .016))
    for k in range(9):
        y = .24 + .032 * k
        s.stroke([(.6 + .02 * math.sin(k), y), (.635, y + .035)], .0045, (.8, .1), .001)
    foam(s, .1, .9, .8)
    return s.result()


def compass():
    s = Sheet(512, 900)
    c = np.array([.5, .52])
    turn = np.linspace(0, 2 * np.pi, 220)
    ring = lambda r: c + np.c_[np.cos(turn), np.sin(turn)] * r
    s.body(ring(.33))
    for r, w in ((.33, .008), (.315, .004), (.2, .005), (.085, .005)):
        s.stroke(ring(r), w, (1, 1), .0004)
    for k in range(64):
        d = np.array([math.cos(k * np.pi / 32), math.sin(k * np.pi / 32)])
        s.stroke([c + d * (.29 if k % 2 == 0 else .302), c + d * .315], .004, (1, 1), .0002)
    for off, step, count, long, wide in ((np.pi / 8, np.pi / 4, 8, .24, .052), (np.pi / 4, np.pi / 2, 4, .33, .075), (0, np.pi / 2, 4, .44, .1)):
        for k in range(count):
            a = off + k * step
            d, n = np.array([math.cos(a), math.sin(a)]), np.array([-math.sin(a), math.cos(a)])
            tip, e, f = c + d * long, c + (d + n) * wide * .7, c + (d - n) * wide * .7
            s.body([c, e, tip, f])
            s.solid([c, e, tip])
            s.stroke([c, f, tip], .005, (1, 1), .0004)
    s.solid(spline([(.5, .0), (.53, .035), (.515, .07), (.5, .085), (.485, .07), (.47, .035), (.5, .0)], False, 6))
    for d in (-1, 1):
        s.stroke(spline([(.5 + d * .012, .08), (.5 + d * .045, .04), (.5 + d * .062, .06), (.5 + d * .045, .075)], False, 7), .008, (.8, .5), .0004)
    s.stroke([(.46, .085), (.54, .085)], .007, (1, 1), .0004)
    return s.result()


def ink():
    small = [mountain(i) for i in range(8)] + [hill(i) for i in range(4)] + [dune(i) for i in range(4)]
    small += [grove(k, i) for k in (0, 1, 2) for i in range(4)] + [wave(i) for i in range(4)]
    a = np.zeros((2048, 2048, 3), np.uint8)
    for k, im in enumerate(small):
        a[k // 8 * 256:k // 8 * 256 + 256, k % 8 * 256:k % 8 * 256 + 256] = im
    for k, im in enumerate([ship(), serpent(), whale(), octopus(), compass()]):
        a[1024 + k // 4 * 512:1536 + k // 4 * 512, k % 4 * 512:k % 4 * 512 + 512] = im
    return a


def fbm(n, rng, base, octaves, fall=.55):
    f = np.fft.fftfreq(n) * n
    k = np.hypot(*np.meshgrid(f, f))
    out = np.zeros((n, n))
    for o in range(octaves):
        c = base * 2 ** o
        x = np.fft.ifft2(np.fft.fft2(rng.normal(size=(n, n))) * np.exp(-((k - c) / (c * .45)) ** 2)).real
        out += x / x.std() * fall ** o
    return out / out.std()


def noise():
    rng = np.random.default_rng(7)
    n = 512
    pack = lambda x: np.clip(127.5 + x * 42, 0, 255)
    fibre = nd.gaussian_filter(rng.normal(size=(n, n)), (.6, 3), mode="wrap") + nd.gaussian_filter(rng.normal(size=(n, n)), (3, .6), mode="wrap")
    return np.dstack([pack(fbm(n, rng, 3, 6)), pack(fibre / fibre.std() * .7 + fbm(n, rng, 60, 2) * .5), pack(fbm(n, rng, 9, 4, .7))]).astype(np.uint8)


def fields():
    rng = np.random.default_rng(11)
    n, g = 1024, 14
    yy, xx = np.mgrid[0:n, 0:n].astype(np.float32)
    owner, best, second = np.zeros((n, n), int), np.full((n, n), 1e9), np.full((n, n), 1e9)
    pts = np.array([((i + .5 + rng.uniform(-.38, .38)) * n / g, (j + .5 + rng.uniform(-.38, .38)) * n / g) for i in range(g) for j in range(g)])
    for k, (px, py) in enumerate(pts):
        dx, dy = np.abs(xx - px), np.abs(yy - py)
        d = np.maximum(np.minimum(dx, n - dx), np.minimum(dy, n - dy) * 1.25)
        near = d < best
        second = np.where(near, best, np.minimum(second, d))
        owner = np.where(near, k, owner)
        best = np.minimum(best, d)
    lane = np.clip((second - best) / 5, 0, 1)
    ang = np.radians(rng.choice([0, 90, 25, 65], len(pts)))
    coord = xx * np.cos(ang[owner]) + yy * np.sin(ang[owner])
    strip = np.floor(coord * (6 + rng.integers(0, 5, len(pts)))[owner] / n * 4 + rng.uniform(0, 9, len(pts))[owner]).astype(int)
    tone = np.random.default_rng(3).uniform(0, 1, 100003)[(owner * 911 + strip * 37) % 100003]
    furrow = .5 + .5 * np.sin(coord * 2 * np.pi / 6)
    return np.dstack([tone * 255, nd.gaussian_filter(lane, 1, mode="wrap") * 255, furrow * 255]).astype(np.uint8)


if __name__ == "__main__":
    sheet = ink()
    save_bin("ink.bin", sheet)
    save_bin("noise.bin", noise())
    save_bin("fields.bin", fields())
    if len(sys.argv) > 1:
        im = np.ones((2048, 2048, 3)) * [244, 239, 224] - sheet[..., 2:3] * .16
        im[sheet[..., 1] == 0] *= .93
        im = im * (1 - sheet[..., :1] / 255) + np.array([29, 43, 51]) * (sheet[..., :1] / 255)
        Image.fromarray(im.astype(np.uint8)).resize((1400, 1400)).save(sys.argv[1])
