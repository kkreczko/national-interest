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


def close():
    return affinity.rotate(cross(24, 24, 22, 6), 45, origin=(24, 24))


def pin():
    return add(rect(15, 4, 18, 5), rect(18, 9, 12, 14), poly((10, 30), (18, 22), (30, 22), (38, 30)), rect(22.4, 30, 3.2, 15))


def menu():
    return add(rect(5, 9, 38, 6), rect(5, 21, 38, 6), rect(5, 33, 38, 6))


def layers():
    sheet = lambda y: poly((24, y), (46, y + 10), (24, y + 20), (2, y + 10))
    return over(over(sheet(24), sheet(14), 2.2), sheet(4), 2.2)


def ballot():
    return add(rect(5, 23, 38, 22).difference(rect(14, 27, 20, 3)), affinity.rotate(rect(15.6, 3, 16.8, 18), 0, origin=(24, 12)).difference(add(rod((19, 11), (22.6, 15), (29.4, 7), w=2.6))))


def speech():
    return add(rect(3, 5, 42, 27), poly((11, 30), (24, 30), (11, 44))).difference(add(rect(9, 12, 30, 3.6), rect(9, 20, 20, 3.6)))


FOLK = {f.__name__: f for f in (man, woman, child, worker, farmer, clerk, soldier, pensioner, student, nurse, doctor, jobless)}
THINGS = {f.__name__: f for f in (coin, coins, scales, growth, price, hand, pillar, stamp, state, factory, people, globe, shield, paper, tools, seat, bed, empty_bed, brigade, ship, wagon, house, ambulance, pill, grave, cradle, case, leaf, block, plus, minus, up, down, onward, close, pin, menu, layers, ballot, speech)}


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
