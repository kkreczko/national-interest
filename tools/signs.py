import json
import math
import os

from shapely import affinity
from shapely.geometry import LineString, Point, Polygon, box
from shapely.ops import unary_union

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "client/assets/signs.json")
GAP = 1.6


def disc(x, y, r):
    return Point(x, y).buffer(r, 24)


def rect(x, y, w, h):
    return box(x, y, x + w, y + h)


def poly(*p):
    return Polygon(p)


def rod(*p, w=3.0):
    return LineString(p).buffer(w / 2, cap_style=2, join_style=2)


def add(*s):
    return unary_union([x.buffer(0) for x in s])


def half(x, y, r):
    return disc(x, y, r).intersection(rect(x - r, y - r, 2 * r, r))


def ell(x, y, a, b):
    return affinity.translate(affinity.scale(disc(0, 0, 1), a, b, origin=(0, 0)), x, y)


def over(back, front, gap=GAP):
    return add(back.difference(front.buffer(gap, join_style=2)), front)


def cross(x, y, r, w):
    return add(rect(x - r, y - w / 2, 2 * r, w), rect(x - w / 2, y - r, w, 2 * r))


def star(x, y, r, inner=.4):
    return Polygon([(x + math.sin(i * math.pi / 5) * r * (1 if i % 2 == 0 else inner), y - math.cos(i * math.pi / 5) * r * (1 if i % 2 == 0 else inner)) for i in range(10)])


HEAD = disc(12, 6.6, 4.5)


def trunk(top=13, foot=47, wide=18, hip=8.6):
    a, b, l, r = 12 - wide / 2, 12 + wide / 2, 12 - hip / 2, 12 + hip / 2
    return poly((a + 2, top), (b - 2, top), (b, top + 2), (b, 30), (b - 3.6, 30), (b - 3.6, 18), (r, 18), (r, foot), (12.6, foot), (12.6, 31.5), (11.4, 31.5), (11.4, foot), (l, foot), (l, 18), (a + 3.6, 18), (a + 3.6, 30), (a, 30), (a, top + 2))


def man():
    return add(HEAD, trunk())


def woman():
    hair = add(disc(12, 6.8, 4.9), poly((7.1, 6.8), (16.9, 6.8), (17.9, 11.4), (6.1, 11.4)))
    dress = poly((6.6, 13), (17.4, 13), (21, 28), (17.8, 28.8), (15.8, 20.5), (20, 37), (4, 37), (8.2, 20.5), (6.2, 28.8), (3, 28))
    return add(hair, dress, rect(7.8, 37, 3.3, 10), rect(12.9, 37, 3.3, 10))


def child():
    body = add(disc(12, 21.5, 4.6), poly((7.2, 27.6), (16.8, 27.6), (18.8, 37), (16, 37.6), (15.6, 35.5), (15.6, 47), (12.8, 47), (12.8, 40), (11.2, 40), (11.2, 47), (8.4, 47), (8.4, 35.5), (8, 37.6), (5.2, 37)))
    return body


def worker():
    hat = add(half(12, 6.2, 5.2), rect(5.4, 5.6, 13.2, 1.9))
    head = add(hat, disc(12, 7.4, 4.2).intersection(rect(6, 8.4, 12, 6)))
    bib = trunk().difference(add(rect(9, 13, 1.3, 5), rect(13.7, 13, 1.3, 5)))
    tool = add(rod((21.6, 12), (21.6, 33), w=2), rect(18.4, 9.4, 6.2, 4.4))
    return over(add(head, bib), tool, 1.1)


def farmer():
    hat = add(ell(12, 5.6, 9.2, 1.7), half(12, 5.6, 4.6))
    head = add(hat, disc(12, 7.6, 4).intersection(rect(6, 7.8, 12, 6)))
    fork = add(rod((21.8, 8), (21.8, 47), w=1.9), rod((18.4, 3), (18.4, 10.4), (25.2, 10.4), (25.2, 3), w=1.7), rod((21.8, 3), (21.8, 11), w=1.7))
    return over(add(head, trunk()), fork, 1.1)


def clerk():
    suit = trunk().difference(add(poly((9.8, 13), (14.2, 13), (12, 21)))).union(poly((11.2, 13), (12.8, 13), (13.2, 18), (12, 19.6), (10.8, 18)))
    case = add(rect(15.8, 30.4, 11, 8.2), rod((19, 31), (19, 28.6), (23.6, 28.6), (23.6, 31), w=1.5))
    return over(add(HEAD, suit), case, 1.1)


def soldier():
    helmet = add(half(12, 6.8, 5.8), rect(5.2, 6, 13.6, 2))
    head = add(helmet, disc(12, 7.4, 4).intersection(rect(6, 8.9, 12, 5)))
    body = trunk().difference(rect(5, 25.2, 14, 1.5))
    gun = add(rod((20.4, 2), (20.4, 20), w=1.8), poly((19, 18), (22, 18), (22, 27), (24, 34), (20.4, 34), (19, 27)))
    return over(add(head, body), gun, 1.1)


def pensioner():
    head = disc(8.6, 13, 4.4)
    back = poly((9.5, 18.4), (14.5, 17), (19.6, 21.5), (20.2, 32), (19.4, 47), (15.6, 47), (15.2, 35.5), (13.6, 35.5), (12.6, 47), (8.8, 47), (10.4, 31), (11.6, 25.5), (7.2, 30.4), (4.2, 30.4), (4.2, 28), (6.4, 28))
    cane = add(rod((3.4, 47), (3.4, 27.4), w=1.9), rod((2.4, 27.4), (7, 27.4), w=1.9))
    return over(add(head, back), cane, .5)


def student():
    board = add(poly((12, .6), (22, 4), (12, 7.4), (2, 4)), rect(8, 5, 8, 3.4), rod((20.2, 4.2), (20.2, 9.6), w=1.5))
    head = add(board, disc(12, 8, 4.1).intersection(rect(6, 9.4, 12, 5)))
    book = rect(14.6, 21, 8.6, 10.6).difference(rect(16.4, 21, 1.1, 10.6))
    return over(add(head, trunk()), book, 1.1)


def nurse():
    cap = poly((7.2, 1.4), (16.8, 1.4), (17.6, 5.6), (6.4, 5.6)).difference(cross(12, 3.5, 1.7, 1.1))
    head = add(cap, disc(12, 7.6, 4.3).intersection(rect(6, 6.6, 12, 7)))
    dress = poly((6.6, 13), (17.4, 13), (21, 28), (17.8, 28.8), (15.8, 20.5), (18.6, 37), (5.4, 37), (8.2, 20.5), (6.2, 28.8), (3, 28))
    return add(head, dress, rect(7.8, 37, 3.3, 10), rect(12.9, 37, 3.3, 10)).difference(cross(12, 21, 2.7, 1.7))


def doctor():
    coat = poly((5.8, 13), (18.2, 13), (20, 15), (20, 29.5), (17, 29.5), (17.8, 38), (6.2, 38), (7, 29.5), (4, 29.5), (4, 15))
    coat = coat.difference(add(poly((9.6, 13), (14.4, 13), (12, 20.5)), rect(11.4, 20, 1.2, 18), rect(7.4, 18, .9, 11.5), rect(15.7, 18, .9, 11.5)))
    mirror = add(disc(12, 2.8, 2.2), rect(6.9, 3.6, 10.2, 1.5))
    return add(over(HEAD, mirror, .7), coat, rect(7.4, 38, 3.7, 9), rect(12.9, 38, 3.7, 9))


def jobless():
    arms = add(poly((3, 14.6), (6.6, 14.6), (6.6, 22), (1.6, 27.6), (-.6, 25.4), (3, 21.2)), poly((21, 14.6), (17.4, 14.6), (17.4, 22), (22.4, 27.6), (24.6, 25.4), (21, 21.2)))
    body = poly((4.6, 13), (19.4, 13), (21, 15), (17, 18), (17.2, 47), (12.9, 47), (12.9, 32), (11.1, 32), (11.1, 47), (6.8, 47), (7, 18), (3, 15))
    return add(HEAD, body, arms)


def coin():
    return disc(24, 24, 21).difference(add(rect(21.4, 12, 5.2, 24), rect(15.6, 17.2, 16.8, 3.4), rect(15.6, 27.4, 16.8, 3.4)))


def coins():
    pile = lambda x, n: add(*[rect(x, 41 - i * 6.6, 18, 5) for i in range(n)])
    return add(pile(4, 3), pile(26, 6))


def scales():
    pan = lambda x, y: add(affinity.scale(half(x, y, 9.4), 1, -.72, origin=(x, y)), rod((x - 8.4, y), (x, 11 + (y - 27) * .42), (x + 8.4, y), w=1.6))
    beam = rod((10, 13.4), (38, 8.8), w=3.6)
    return add(rect(22, 5, 4, 37), rect(13, 41, 22, 4), beam, pan(10.4, 30), pan(37.6, 25))


def growth():
    return add(rect(4, 34, 8, 10), rect(15, 26, 8, 18), rect(26, 18, 8, 26), rect(37, 8, 8, 36), poly((4, 26), (22, 9.6), (22, 15), (4, 31)), poly((14, 4), (27, 4), (27, 17)))


def price():
    tag = poly((4, 14), (15, 4), (44, 4), (44, 30), (15, 30), (4, 20)).difference(disc(13, 17, 2.9))
    up = add(poly((29.5, 7.5), (38, 17), (32, 17), (32, 26), (27, 26), (27, 17), (21, 17)))
    return add(tag.difference(up), rect(15, 34, 29, 4), rect(15, 41, 29, 4))


def hand():
    palm = poly((13, 22), (37, 22), (37, 31), (33, 38), (33, 46), (17, 46), (17, 39), (13, 33))
    finger = lambda x, t: rect(x, t, 5.1, 24 - t).union(disc(x + 2.55, t, 2.55))
    thumb = poly((14.5, 34), (4.6, 24.8), (8.4, 20.8), (15, 26.6))
    return add(palm, finger(13, 9), finger(19.3, 5), finger(25.6, 6), finger(31.9, 10.4), thumb)


def pillar():
    shaft = rect(13, 11, 22, 27).difference(add(rect(18, 13, 1.8, 23), rect(23.1, 13, 1.8, 23), rect(28.2, 13, 1.8, 23)))
    return add(rect(5, 3, 38, 5), rect(9.4, 7, 29.2, 4), shaft, rect(9.4, 37, 29.2, 4), rect(5, 40, 38, 5))


def stamp():
    return add(disc(24, 9.6, 6.4), poly((21, 14), (27, 14), (29, 28), (19, 28)), rect(9, 27, 30, 8.6), rect(9, 39.6, 30, 4.4))


def state():
    roof = poly((24, 2), (46, 15), (46, 18.4), (2, 18.4), (2, 15)).difference(disc(24, 11.6, 2.9))
    cols = add(*[rect(x, 20.6, 6, 17) for x in (5, 15.7, 26.4, 37)])
    return add(roof, cols, rect(3.4, 37.4, 41.2, 3.6), rect(1, 42.6, 46, 3.6))


def factory():
    hall = poly((2, 45), (2, 27), (13, 20), (13, 27), (24, 20), (24, 27), (35, 20), (35, 45)).difference(add(*[rect(x, 32, 5.4, 5.4) for x in (5.4, 15, 24.6)]))
    chimney = poly((37, 45), (38.4, 9), (44.6, 9), (46, 45))
    smoke = add(disc(40, 4.4, 2.8), disc(35, 5.6, 3.6), disc(28.4, 7.4, 4.4))
    return add(hall, chimney, smoke)


def people():
    a = affinity.scale(man(), .86, .86, origin=(12, 47))
    left, right = affinity.translate(a, -.8, 0), affinity.translate(a, 24.8, 0)
    return over(add(left, right), affinity.translate(woman(), 12, 0), 1.3)


def globe():
    ball = disc(24, 21, 18)
    lines = add(rect(4, 20.2, 40, 1.7), rect(23.1, 2, 1.8, 40), ell(24, 21, 9.4, 18).boundary.buffer(.85), rod((8, 12), (40, 12), w=1.6), rod((8, 30), (40, 30), w=1.6))
    ring = disc(24, 21, 22.2).boundary.buffer(1.5).intersection(poly((24, 21), (48, 2), (48, 47), (16, 47)))
    return add(ball.difference(lines), ring, rect(22, 42, 4, 3), rect(13, 43.4, 22, 3.2))


def shield():
    body = Polygon([(5, 4), (43, 4), (43, 24)] + [(24 + 19 * math.cos(a), 24 + 21 * math.sin(a) ** 1.25) for a in [math.pi * i / 40 for i in range(1, 40)]] + [(5, 24)])
    return body.difference(star(24, 21, 12))


def paper():
    page = rect(3, 5, 34, 39)
    ink = add(rect(8, 10, 24, 6), rect(8, 20, 11, 10), rect(22, 20, 10, 2.6), rect(22, 25, 10, 2.6), rect(8, 34, 24, 2.6), rect(8, 38.6, 24, 2))
    return add(page.difference(ink), poly((39.4, 13), (45, 13), (45, 44), (39.4, 44)))


def tools():
    return over(affinity.rotate(add(rect(21.4, 14, 5.2, 32), poly((13, 4), (37, 4), (37, 13), (13, 13))), -42, origin=(24, 24)), affinity.rotate(add(rect(21.6, 12, 4.8, 34), disc(24, 9, 8).difference(rect(21.2, -2, 5.6, 11))), 42, origin=(24, 24)), 1.5)


def seat():
    return add(poly((12, 4), (36, 4), (37.6, 25), (10.4, 25)), rect(8, 27, 32, 7), rect(4.6, 18, 4, 20), rect(39.4, 18, 4, 20), rect(12, 36, 4, 9), rect(32, 36, 4, 9))


def bed():
    return add(rect(2, 8, 4.6, 36), rect(41.4, 20, 4.6, 24), rect(6, 31, 36, 6.4), disc(12.6, 24, 4.6), poly((19, 19.6), (39.8, 22.6), (39.8, 29.4), (19, 29.4)))


def empty_bed():
    return add(rect(2, 8, 4.6, 36), rect(41.4, 20, 4.6, 24), rect(6, 31, 36, 6.4))


def brigade():
    hull = poly((3, 26), (41, 26), (46, 31.4), (43, 34), (5, 34), (2, 30))
    track = add(rect(8, 33, 32, 11), disc(8, 38.5, 5.5), disc(40, 38.5, 5.5)).difference(add(*[disc(x, 38.5, 2.7) for x in (9, 16.5, 24, 31.5, 39)]))
    turret = poly((12, 16), (28, 16), (32, 24.4), (9, 24.4))
    return add(hull, track.difference(rect(0, 32, 48, 3.4)), turret, rect(29, 17.4, 18, 3.2), rect(16, 12, 7, 4))


def ship():
    return add(poly((2, 31), (46, 31), (40, 41), (8, 41)), rect(10, 21.6, 25, 7.8).difference(add(*[rect(x, 24, 3, 3) for x in (13, 19, 25, 30.4)])), rect(14, 14.6, 14, 5.4), rect(17, 4, 6.4, 9), rod((41, 30), (41, 12), w=2), rect(2, 43, 44, 2.6))


def wagon():
    return add(rect(3, 11, 42, 22).difference(add(*[rect(x, 14, 1.8, 16) for x in (12, 20.4, 28.8, 36)])), rect(1, 34, 46, 3), disc(12, 40.6, 4.6), disc(36, 40.6, 4.6), rect(3, 7.4, 42, 2.4))


def house():
    return add(poly((24, 3), (46, 23), (41, 23), (24, 9), (7, 23), (2, 23)), poly((24, 12), (40, 25), (40, 45), (8, 45), (8, 25)).difference(add(rect(20, 32, 8, 13), rect(12, 28, 5, 5), rect(31, 28, 5, 5))))


def ambulance():
    van = poly((2, 11), (31, 11), (31, 17), (39, 17), (46, 26), (46, 37), (2, 37)).difference(add(poly((33.6, 19.6), (37.8, 19.6), (42.4, 26), (33.6, 26)), cross(15.6, 23, 7, 4.4)))
    wheels = add(disc(12, 38.5, 5), disc(36, 38.5, 5))
    return add(over(van, wheels, 1.5).difference(add(disc(12, 38.5, 1.7), disc(36, 38.5, 1.7))), rect(24, 6.6, 6, 3))


def pill():
    whole = affinity.rotate(add(rect(12, 15, 24, 18), disc(12, 24, 9), disc(36, 24, 9)), -40, origin=(24, 24))
    return whole.difference(affinity.rotate(rect(22.8, 10, 2.4, 28), -40, origin=(24, 24))).difference(affinity.rotate(rect(27.6, 18.4, 9, 2.4), -40, origin=(24, 24)))


def grave():
    stone = add(rect(12, 17, 24, 23), disc(24, 17, 12)).difference(add(rect(17, 19, 14, 2.6), rect(17, 25, 14, 2.6)))
    return add(rect(3, 41.6, 42, 4), stone)


def cradle():
    bowl = Polygon([(6, 20), (42, 20)] + [(24 + 18 * math.cos(a), 20 + 17 * math.sin(a)) for a in [math.pi * i / 24 for i in range(1, 24)]])
    hood = disc(24, 20, 18).intersection(poly((24, 20), (24, 0), (0, 0), (0, 20)))
    return add(bowl.difference(rect(0, 18, 48, 3.4)), hood, disc(13, 41, 4.4), disc(35, 41, 4.4))


def case():
    return add(rect(4, 14, 40, 28).difference(add(rect(11, 14, 2, 28), rect(35, 14, 2, 28))), rod((17, 14.5), (17, 7.6), (31, 7.6), (31, 14.5), w=3.6))


def leaf():
    return add(rect(5, 8, 38, 9), rect(5, 19.4, 38, 25).difference(add(*[rect(x, y, 6, 5) for x in (10, 21, 32) for y in (24, 33.6)])), rect(13, 3, 4, 8), rect(31, 3, 4, 8))


def block():
    return rect(4, 4, 40, 40)


def plus():
    return cross(24, 24, 19, 11)


def minus():
    return rect(5, 18.5, 38, 11)


def up():
    return poly((24, 6), (45, 41), (3, 41))


def down():
    return poly((24, 42), (45, 7), (3, 7))


def onward():
    return poly((14, 6), (22, 6), (38, 24), (22, 42), (14, 42), (30, 24))


def back():
    return affinity.scale(onward(), -1, 1, origin=(24, 24))


def close():
    return affinity.rotate(cross(24, 24, 22, 6), 45, origin=(24, 24))


def pin():
    return add(rect(15, 4, 18, 5), rect(18, 9, 12, 14), poly((10, 30), (18, 22), (30, 22), (38, 30)), rect(22.4, 30, 3.2, 15))


def menu():
    return add(rect(5, 9, 38, 6), rect(5, 21, 38, 6), rect(5, 33, 38, 6))


def layers():
    sheet = lambda y: poly((24, y), (46, y + 10), (24, y + 20), (2, y + 10))
    return over(over(sheet(24), sheet(14), 2.2), sheet(4), 2.2)


def wall():
    curve = rod((6, 18), (11.5, 12.5), (17, 16), (25, 8.6), w=2.8)
    bars = add(rect(34, 34, 2.8, 5), rect(38, 28, 2.8, 11))
    words = add(rect(7, 31.4, 17, 2.6), rect(7, 36.6, 11, 2.6))
    return add(rect(3, 4, 25, 19).difference(curve), rect(31, 4, 14, 14), rect(31, 21, 14, 23).difference(bars), rect(3, 26, 25, 18).difference(words))


def ballot():
    return add(rect(5, 23, 38, 22).difference(rect(14, 27, 20, 3)), affinity.rotate(rect(15.6, 3, 16.8, 18), 0, origin=(24, 12)).difference(add(rod((19, 11), (22.6, 15), (29.4, 7), w=2.6))))


def speech():
    return add(rect(3, 5, 42, 27), poly((11, 30), (24, 30), (11, 44))).difference(add(rect(9, 12, 30, 3.6), rect(9, 20, 20, 3.6)))


def waiter():
    apron = trunk().difference(add(rect(3, 25.4, 18, 1.2), poly((10.6, 13), (13.4, 13), (12, 16.6))))
    tray = add(rect(13.4, 15.4, 13.4, 2), poly((18, 14.6), (18.6, 8), (22.4, 8), (23, 14.6)))
    return over(add(HEAD, apron, poly((6.4, 27), (17.6, 27), (18.4, 39), (5.6, 39))), tray, 1.1)


def engineer():
    glasses = add(disc(10, 6.4, 1.5), disc(14, 6.4, 1.5), rect(10, 6, 4, .8))
    suit = trunk().difference(add(poly((10, 13), (14, 13), (12, 18.6)), rect(11.5, 18, 1, 12)))
    plan = add(affinity.rotate(rect(17, 18, 4.6, 20), 14, origin=(19, 28)), affinity.rotate(rect(15.9, 17, 6.8, 2.4), 14, origin=(19, 28)))
    return over(add(HEAD.difference(glasses), suit), plan, 1.1)


def official():
    cap = add(poly((5.6, 1.4), (18.4, 1.4), (16.6, 5), (7.4, 5)), rect(6.4, 5.8, 11.2, 1.6))
    head = add(cap, disc(12, 7.4, 4.1).intersection(rect(6, 8.2, 12, 6)))
    coat = trunk().difference(add(rect(11.5, 13, 1, 17), disc(9.2, 17, .9), disc(9.2, 21, .9), disc(9.2, 25, .9)))
    bag = add(rect(15, 27, 9.4, 8), rod((5.4, 14), (18.6, 28), w=1.5))
    return over(add(head, coat), bag, .9)


def owner():
    hat = add(rect(7.8, -.2, 8.4, 5.6), rect(4.8, 5.2, 14.4, 1.8))
    head = add(hat, disc(12, 7.8, 4.1).intersection(rect(6, 7.8, 12, 6)))
    coat = add(trunk(), poly((6.6, 24), (17.4, 24), (19, 37), (13, 37), (12, 30), (11, 37), (5, 37))).difference(poly((9.8, 13), (14.2, 13), (12, 22)))
    cane = add(rod((22, 26), (22, 47), w=1.8), rect(20, 24.6, 4, 2))
    return over(add(head, coat), cane, 1.1)


def prisoner():
    bands = add(*[rect(0, y, 28, 1.9) for y in (16.4, 20.6, 24.8, 29, 33.2, 37.4, 41.6)])
    cap = add(rect(7.4, 1.6, 9.2, 3.8), disc(12, 7, 4.3).intersection(rect(6, 6.4, 12, 6)))
    return add(cap, trunk().difference(bands))


def refugee():
    pack = add(disc(3.6, 17.4, 5.4), rod((3.6, 14), (13, 13.4), w=1.6))
    body = poly((9, 13.4), (16.4, 13.4), (20.6, 25.6), (17.8, 26.8), (15.6, 21.8), (16, 31), (21.6, 46), (17.8, 47), (12.4, 34), (8.6, 47), (4.8, 47), (8.8, 30))
    return over(add(disc(14.4, 7, 4.4), body), pack, .9)


def flood():
    wave = lambda y: Polygon([(x, y + 2.6 * math.sin(x * math.pi / 8)) for x in range(1, 48)] + [(x, y + 4.4 + 2.6 * math.sin(x * math.pi / 8)) for x in range(47, 0, -1)])
    home = add(poly((24, 3), (40, 15), (8, 15)), rect(12, 15, 24, 11).difference(rect(20.6, 18, 6.8, 5)))
    return add(over(home, add(wave(24), rect(0, 27, 48, 21)), .9).difference(rect(0, 27, 48, 21)), wave(24), wave(33), wave(41.4))


def storm():
    arm = [(24 + (3 + 17 * t) * math.cos(4.4 * t), 24 + (3 + 17 * t) * math.sin(4.4 * t)) for t in [i / 30 for i in range(31)]]
    blade = LineString(arm).buffer(3.1, cap_style=1)
    return add(blade, affinity.rotate(blade, 180, origin=(24, 24)), disc(24, 24, 7)).difference(disc(24, 24, 3.4))


def fire():
    out = Polygon([(24, 1), (31, 10), (35, 17), (38, 14), (42, 25), (41, 35), (35, 43), (24, 47), (13, 43), (7, 35), (6, 26), (11, 18), (14, 22), (17, 11)]).buffer(1).buffer(-1)
    core = Polygon([(24, 23), (30, 31), (31, 37), (28, 42), (24, 43.6), (20, 42), (17, 37), (18.4, 31)])
    return out.difference(core)


def sun():
    rays = add(*[affinity.rotate(poly((21, 11.6), (27, 11.6), (24, 1)), i * 30, origin=(24, 24)) for i in range(12)])
    return add(disc(24, 24, 10.4), rays)


def snow():
    arm = add(rect(22.4, 2, 3.2, 22), rod((16.6, 5.4), (24, 12), (31.4, 5.4), w=3), rod((19, 13.4), (24, 18), (29, 13.4), w=2.6))
    return add(*[affinity.rotate(arm, i * 60, origin=(24, 24)) for i in range(6)])


def quake():
    crack = poly((22, 0), (28, 0), (24, 14), (31, 20), (23, 33), (27, 48), (21, 48), (17, 33), (24, 21), (17, 15))
    home = add(poly((24, 4), (44, 20), (4, 20)), rect(8, 20, 32, 20))
    return add(home.difference(crack), rect(1, 42, 46, 4).difference(crack))


def germ():
    spikes = add(*[affinity.rotate(add(rect(22.8, 4, 2.4, 9), disc(24, 4.6, 3)), i * 40, origin=(24, 24)) for i in range(9)])
    return add(disc(24, 24, 12.6), spikes).difference(add(disc(20, 20, 2.7), disc(28.6, 23, 2.2), disc(22, 29.4, 2.4)))


def blast():
    burst = Polygon([(24 + math.sin(i * math.pi / 11) * (22 if i % 2 == 0 else 12.4), 19 - math.cos(i * math.pi / 11) * (19 if i % 2 == 0 else 10.4)) for i in range(22)])
    return add(over(add(rect(4, 28, 40, 17), poly((33, 30), (34, 12), (40, 12), (41, 30))), burst, 1.6))


def crops():
    ear = add(rect(22.8, 9, 2.4, 38), ell(24, 5.4, 3, 5))
    for i in range(4):
        y = 14 + i * 6.6
        grain = affinity.rotate(ell(24, y - 5, 2.9, 5.2), 38, origin=(24, y))
        ear = add(ear.difference(add(grain, affinity.scale(grain, -1, 1, origin=(24, y))).buffer(.7)), grain, affinity.scale(grain, -1, 1, origin=(24, y)))
    return ear


def rood():
    return add(rect(20.6, 2, 6.8, 44), rect(9, 12, 30, 6.8))


def crescent():
    return add(disc(21, 24, 20).difference(disc(28, 21, 16.4)), star(33.4, 20, 8.4))


def wheel():
    ring = disc(24, 24, 22).difference(disc(24, 24, 17))
    spokes = add(*[affinity.rotate(rect(22.6, 4, 2.8, 20), i * 45, origin=(24, 24)) for i in range(8)])
    return add(ring, spokes, disc(24, 24, 5.4)).difference(disc(24, 24, 2.2))


def hexagram():
    one = poly((24, 1), (44, 35.4), (4, 35.4))
    line = lambda t: t.difference(affinity.scale(t, .66, .66, origin=(24, 24)))
    return add(line(one), line(affinity.rotate(one, 180, origin=(24, 24))))


def lotus():
    petal = Polygon([(24, 8)] + [(24 + 7 * math.sin(math.pi * i / 12), 8 + 30 * i / 12) for i in range(1, 12)] + [(24, 38)] + [(24 - 7 * math.sin(math.pi * i / 12), 8 + 30 * i / 12) for i in range(11, 0, -1)])
    out = petal
    for a in (34, 66):
        for side in (1, -1):
            out = over(affinity.rotate(petal, a * side, origin=(24, 38)), out, 1.2)
    return add(out, rect(9, 41.6, 30, 3.4))


def candle():
    flame = Polygon([(24, 1), (29, 9), (28.4, 14), (24, 16.6), (19.6, 14), (19, 9)]).buffer(.6)
    return add(flame, rect(23.2, 16, 1.6, 4), rect(17, 19.6, 14, 21), rect(9, 41.6, 30, 4.4))


def circle():
    return disc(24, 24, 20).difference(disc(24, 24, 14.6))


def bars():
    return add(rect(5, 4, 38, 5), rect(5, 39, 38, 5), *[rect(x, 8, 4, 32) for x in (6.4, 16.8, 27.2, 37.6)], rect(5, 22, 38, 3.4))


def levee():
    wave = Polygon([(x, 22 + 1.7 * math.sin(x * math.pi / 5)) for x in range(1, 20)] + [(19, 40), (1, 40)])
    bank = poly((27, 14), (34, 14), (47, 40), (15, 40))
    return add(over(wave, bank, 1.6), rect(1, 42, 46, 3.6))


def dam():
    wall = poly((14, 6), (34, 6), (39, 44), (9, 44)).difference(add(*[rect(x, 19, 3.4, 16) for x in (15.6, 22.3, 29)]))
    return add(wall, rect(1, 12, 11.4, 5), rect(35.6, 12, 11.4, 5), rect(1, 20, 10.4, 3), rect(36.6, 20, 10.4, 3))


def siren():
    dome = add(half(24, 26, 11), rect(13, 25.6, 22, 9)).difference(rect(19, 21, 3, 11))
    rays = add(*[affinity.rotate(rect(22.4, 1, 3.2, 8.6), a, origin=(24, 26)) for a in (-62, -31, 0, 31, 62)])
    return add(dome, rays, rect(8, 37, 32, 7))


def umbrella():
    dome = half(24, 24, 21.6).difference(add(disc(9.6, 25, 7.2), disc(24, 25, 7.2), disc(38.4, 25, 7.2)))
    return add(dome, rect(22.6, 1, 2.8, 5), rod((24, 18), (24, 41), (20.6, 44.4), (16.4, 41.4), w=2.8))


def engine():
    cab = add(rect(2, 20, 30, 15), poly((33.4, 16), (42, 16), (46, 25), (46, 35), (33.4, 35))).difference(add(poly((36, 18.6), (40.6, 18.6), (43, 25), (36, 25)), rect(6, 24, 22, 2.4)))
    ladder = add(affinity.rotate(add(rect(2, 10, 34, 1.9), rect(2, 15.4, 34, 1.9), *[rect(x, 10, 1.8, 7) for x in (5, 12, 19, 26, 33)]), -9, origin=(2, 17)))
    wheels = add(disc(11, 37.6, 5), disc(37, 37.6, 5))
    return add(over(cab, wheels, 1.4), ladder.difference(rect(0, 19, 48, 20)))


def banner():
    cloth = Polygon([(12, 5)] + [(12 + x, 5 + 2.6 * math.sin(x * math.pi / 15)) for x in range(1, 33)] + [(44 - x, 27 + 2.6 * math.sin((32 - x) * math.pi / 15)) for x in range(0, 33)])
    return add(rect(5.4, 2, 4.2, 44), cloth)


def chain():
    link = ell(24, 24, 11.4, 8.4).difference(ell(24, 24, 5.8, 2.9))
    left, right = affinity.translate(affinity.rotate(link, -45, origin=(24, 24)), -10.6, 10.6), affinity.translate(affinity.rotate(link, -45, origin=(24, 24)), 10.6, -10.6)
    gap = affinity.rotate(rect(-4, 21.4, 56, 5.2), 45, origin=(24, 24))
    spark = add(*[affinity.rotate(rect(22.4, 1, 3.2, 10), a, origin=(24, 24)) for a in (-66, -45, -24, 114, 135, 156)])
    return add(add(left, right).difference(gap), spark)


def book():
    side = poly((4, 8), (15, 6), (23, 10), (23, 43), (15, 39), (4, 41)).difference(add(poly((8, 15), (19, 15.6), (19, 18.4), (8, 17.8)), poly((8, 22), (19, 22.6), (19, 25.4), (8, 24.8)), poly((8, 29), (19, 29.6), (19, 32.4), (8, 31.8))))
    return add(side, affinity.scale(side, -1, 1, origin=(24, 24)))


def bus():
    body = rect(5, 6, 38, 32).difference(add(rect(9, 11, 30, 13), disc(12, 31, 2.6), disc(36, 31, 2.6), rect(18, 29.6, 12, 2.6)))
    return add(body, rect(9, 39.4, 7, 5.6), rect(32, 39.4, 7, 5.6), rect(1.4, 14, 2.4, 9), rect(44.2, 14, 2.4, 9))


def envelope():
    return rect(3, 9, 42, 30).difference(add(rod((3, 10), (24, 27), (45, 10), w=2.6), rod((3, 39), (17.6, 25), w=2), rod((45, 39), (30.4, 25), w=2)))


def antenna():
    wave = lambda r: disc(24, 13, r).difference(disc(24, 13, r - 2.8)).difference(poly((24, 13), (48, -14), (0, -14))).difference(poly((24, 13), (52, 48), (-4, 48)))
    mast = poly((22, 13), (26, 13), (35, 46), (13, 46)).difference(add(poly((22.6, 23), (25.4, 23), (26.6, 28), (21.4, 28)), poly((20.6, 31.6), (27.4, 31.6), (30.4, 42), (17.6, 42))))
    return add(mast, disc(24, 12, 3.4), wave(11.6), wave(18.4))


def drop():
    out = Polygon([(24, 2)] + [(24 + 14.6 * math.cos(a), 31 + 14.6 * math.sin(a)) for a in [-.45 + (math.pi + .9) * i / 30 for i in range(31)]])
    return out.difference(LineString([(24 + 9 * math.cos(a), 31 + 9 * math.sin(a)) for a in [1.7 + 1.3 * i / 12 for i in range(13)]]).buffer(1.5))


def road():
    return poly((18, 3), (30, 3), (45, 45), (3, 45)).difference(add(rect(23, 6, 2, 6), rect(22.5, 17, 3, 8), rect(21.8, 31, 4.4, 10)))


def tree():
    return add(poly((24, 1), (34, 14), (29.6, 14), (39, 26), (33, 26), (43, 38), (5, 38), (15, 26), (9, 26), (18.4, 14), (14, 14)), rect(20.8, 39, 6.4, 8))


def eye():
    lens = disc(24, 38, 25).intersection(disc(24, 10, 25))
    return add(lens.difference(disc(24, 24, 9.2)), disc(24, 24, 6.2).difference(disc(26, 22, 1.9)))


def gate():
    pole = affinity.rotate(rect(9, 20, 38, 6), -14, origin=(9, 23)).difference(affinity.rotate(add(rect(17, 18, 5, 10), rect(28, 18, 5, 10), rect(39, 18, 5, 10)), -14, origin=(9, 23)))
    return add(pole, rect(3, 14, 8.4, 31).difference(rect(5.6, 18, 3.2, 5)), rect(1, 42, 18, 4))


def bolt():
    return poly((28, 1), (9, 27), (21, 27), (17, 47), (39, 19), (26.4, 19), (33, 1))


def heart():
    side = Polygon([(24, 13)] + [(24 + 10.6 + 11 * math.cos(a), 15.6 - 11 * math.sin(a)) for a in [math.pi * .93 - i * math.pi * 1.1 / 24 for i in range(25)]] + [(24, 45)])
    return add(side, affinity.scale(side, -1, 1, origin=(24, 24)))


def tube():
    glass = add(rect(14, 3, 20, 4.4), rect(17, 6, 14, 30), disc(24, 36, 7))
    return glass.difference(rect(20, 9, 8, 11))


def mask():
    face = poly((8, 15), (24, 11), (40, 15), (38.4, 31), (24, 38), (9.6, 31)).difference(add(rect(13, 19, 22, 2), rect(13.4, 24, 21.2, 2), rect(14.6, 29, 18.8, 2)))
    ear = lambda s: ell(24 + s * 17, 22.4, 6, 7).difference(ell(24 + s * 17, 22.4, 3.8, 4.8))
    return over(add(ear(1), ear(-1)), face, 0)


def needle():
    body = add(rect(17.6, 12, 12.8, 22).difference(add(rect(17.6, 17, 6, 1.7), rect(17.6, 21.6, 6, 1.7), rect(17.6, 26.2, 6, 1.7))), rect(13, 9, 22, 3.4), rect(22, 3, 4, 7), rect(17, 0.6, 14, 3), rect(21, 34, 6, 3.6), rect(23.2, 37, 1.6, 11))
    return affinity.rotate(body, 40, origin=(24, 24))


def bread():
    loaf = add(rect(5, 22, 38, 20), ell(24, 21, 21, 12)).difference(add(*[affinity.rotate(rect(x, 14, 2.4, 13), 24, origin=(x, 20)) for x in (13, 23, 33)]))
    return loaf


def bowl():
    dish = half(24, 24, 20)
    return add(affinity.scale(dish, 1, -1, origin=(24, 25)), rect(2, 21.6, 44, 3.4), rect(15, 43, 18, 3.4))


FOLK = {f.__name__: f for f in (man, woman, child, worker, farmer, clerk, soldier, pensioner, student, nurse, doctor, jobless, waiter, engineer, official, owner, prisoner, refugee)}
THINGS = {f.__name__: f for f in (coin, coins, scales, growth, price, hand, pillar, stamp, state, factory, people, globe, shield, paper, tools, seat, bed, empty_bed, brigade, ship, wagon, house, ambulance, pill, grave, cradle, case, leaf, block, plus, minus, up, down, onward, back, close, pin, menu, layers, wall, ballot, speech, flood, storm, fire, sun, snow, quake, germ, blast, crops, rood, crescent, wheel, hexagram, lotus, candle, circle, bars, levee, dam, siren, umbrella, engine, banner, chain, book, bus, envelope, antenna, drop, road, tree, eye, gate, bolt, heart, tube, mask, needle, bread, bowl)}


def ring(points):
    n = lambda v: ("%.2f" % v).rstrip("0").rstrip(".")
    return "M" + "L".join("%s %s" % (n(x), n(y)) for x, y in list(points)[:-1]) + "Z"


def path(shape):
    parts = [shape] if shape.geom_type == "Polygon" else [g for g in shape.geoms if g.geom_type == "Polygon"]
    return "".join(ring(p.exterior.simplify(.02).coords) + "".join(ring(h.simplify(.02).coords) for h in p.interiors) for p in parts)


def main():
    signs = {}
    for table, wide in ((FOLK, 28), (THINGS, 48)):
        for name, make in table.items():
            shape = affinity.translate(make(), 2, 0) if wide == 28 else make()
            signs[name] = [wide, path(shape.intersection(rect(0, 0, wide, 48)))]
    with open(OUT, "w") as f:
        json.dump(signs, f, indent=0)
        f.write("\n")
    print(len(signs), "signs")


if __name__ == "__main__":
    main()
