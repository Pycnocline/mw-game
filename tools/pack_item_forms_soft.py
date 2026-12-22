"""Item icon shapes, second half: containers, small parts, farm goods and clothes. See `pack_item_forms`."""
import math

from pack_item_forms import GLASS, HULL, STEEL, WOOD, _ball, _disc, _slab
from pack_palette import RAMPS


# containers and small parts -----------------------------------------------------------------

def capsule(c, r):
    c.rect(5, 1, 11, 3, STEEL[3])
    c.rect(3.5, 3, 12.5, 14, r[2])
    c.rect(3.5, 3, 5.5, 14, r[4])
    c.rect(10.5, 3, 12.5, 14, r[1])
    c.rect(3.5, 6, 12.5, 7, STEEL[1])
    c.rect(3.5, 11, 12.5, 12, STEEL[1])
    c.rect(4, 14, 12, 15, STEEL[0])


def cell(c, r):
    c.rect(6, 1, 10, 3, STEEL[4])
    _slab(c, 4, 3, 12, 15, HULL)
    for y in (5, 8, 11):
        c.rect(5.5, y, 10.5, y + 2, r[2])
        c.rect(5.5, y, 10.5, y + 0.8, r[4])


def flask(c, r):
    c.poly([(6.5, 1.5), (9.5, 1.5), (9.5, 6), (13, 12), (12, 14.5), (4, 14.5), (3, 12), (6.5, 6)], GLASS[2])
    c.poly([(5.6, 9), (10.4, 9), (12, 12), (11.4, 13.6), (4.6, 13.6), (4, 12)], r[2])
    c.poly([(5.6, 9), (10.4, 9), (10.9, 10), (5.1, 10)], r[4])
    c.rect(6, 1, 10, 2.5, WOOD[2])
    c.rect(6.8, 3, 7.4, 7, GLASS[4])


def bag(c, r):
    c.poly([(5, 5), (11, 5), (14, 11), (12.5, 14.5), (3.5, 14.5), (2, 11)], r[2])
    c.poly([(5, 5), (7, 5), (5, 14.5), (3.5, 14.5), (2, 11)], r[3])
    c.poly([(11, 5), (14, 11), (12.5, 14.5), (10.5, 14.5)], r[1])
    c.poly([(4, 1.5), (12, 1.5), (11, 4.5), (5, 4.5)], r[3])
    c.rect(4.8, 4.2, 11.2, 5.6, RAMPS["gold"][2])


def crate(c, r):
    c.poly([(2, 6), (8, 3), (14, 6), (8, 9)], r[4])
    c.poly([(2, 6), (8, 9), (8, 15), (2, 12)], r[2])
    c.poly([(14, 6), (8, 9), (8, 15), (14, 12)], r[1])
    c.poly([(4.4, 4.8), (6, 4), (12, 7), (12, 9), (10.4, 9.6), (10.4, 7.8)], RAMPS["gold"][2])


def pot(c, r):
    c.rect(4, 3, 12, 5, r[3])
    _ball(c, 8, 9.5, 6, 5, r)
    c.rect(5, 2.5, 11, 3.5, r[0])
    c.rect(5, 13.5, 11, 15, r[0])


def coil(c, r):
    c.rect(3, 2, 13, 4, WOOD[3])
    c.rect(3, 12, 13, 14, WOOD[1])
    for i in range(4):
        c.rect(4, 4 + i * 2, 12, 5 + i * 2, r[3])
        c.rect(4, 5 + i * 2, 12, 6 + i * 2, r[1])
    c.rect(5, 4, 6.5, 12, r[4])


def ring(c, r):
    c.poly(_disc(8, 8, 6.5), r[1])
    c.poly(_disc(7.6, 7.6, 6), r[3])
    c.poly(_disc(8, 8, 3.8), r[0])
    c.poly(_disc(8.3, 8.3, 3.4), (0, 0, 0, 0))


def rotor(c, r):
    for i in range(6):
        a = math.pi * i / 3 + 0.2
        tip = [(8 + 7 * math.cos(a + d), 8 + 7 * math.sin(a + d)) for d in (-0.1, 0.35)]
        c.poly([(8, 8), *tip], r[3 if i in (2, 3, 4) else 2])
    _ball(c, 8, 8, 2.4, 2.4, STEEL)


def crystal(c, r):
    c.poly([(8, 1), (12, 5), (11, 13), (8, 15), (5, 13), (4, 5)], r[2])
    c.poly([(8, 1), (4, 5), (5, 13), (7, 6)], r[4])
    c.poly([(8, 1), (12, 5), (11, 13), (9.5, 6)], r[1])
    c.poly([(7, 6), (9.5, 6), (8, 15)], r[3])


def orb(c, r):
    _ball(c, 8, 8, 6.4, 6.4, r)


def pellets(c, r):
    for x, y in ((5, 10.5), (11, 10.5), (8, 5.5)):
        _ball(c, x, y, 2.9, 2.9, r)


def bricks(c, r):
    for x, y in ((1.5, 9), (8.3, 9), (4.9, 4)):
        _slab(c, x, y, x + 6.2, y + 4.4, r)


def lens(c, r):
    c.poly(_disc(8, 8, 6.6), STEEL[2])
    c.poly(_disc(7.7, 7.7, 6.2), STEEL[4])
    c.poly(_disc(8, 8, 5), r[2])
    c.poly(_disc(6.5, 6.2, 2.2, 1.6), r[4])


def bulb(c, r):
    _ball(c, 8, 6, 5, 5, r)
    c.rect(6, 10.5, 10, 14, STEEL[2])
    c.rect(6, 11.5, 10, 12.2, STEEL[4])


# farm ------------------------------------------------------------------------------------------

def seeds(c, r):
    for x, y in ((5, 4.5), (10.5, 5.5), (7.5, 9), (4, 12), (12, 11.5)):
        c.poly(_disc(x, y, 1.9, 2.5), r[1])
        c.poly(_disc(x - 0.3, y - 0.4, 1.3, 1.7), r[3])


def sapling(c, r):
    c.rect(7.3, 7, 8.7, 14.5, WOOD[1])
    for x, y, w in ((8, 4, 3.6), (4.8, 7.5, 2.8), (11.2, 7.5, 2.8)):
        _ball(c, x, y, w, w * 0.85, r)
    c.rect(4.5, 14, 11.5, 15, RAMPS["soil"][2])


def comb(c, r):
    for x, y in ((4.5, 4.5), (10.5, 4.5), (7.5, 9), (13.2, 9), (4.5, 13), (10.5, 13)):
        c.poly(_disc(x, y, 3, 2.7, 6), r[1])
        c.poly(_disc(x, y, 2.3, 2, 6), r[3])
        c.poly(_disc(x + 0.3, y + 0.3, 1.2, 1, 6), r[2])


def frame(c, r):
    _slab(c, 1.5, 2, 14.5, 14, WOOD)
    c.rect(3, 4, 13, 12.5, r[1])
    for y in range(3):
        for x in range(4):
            c.rect(3.5 + x * 2.5 - (y % 2) * 0.5, 4.6 + y * 2.7, 5 + x * 2.5 - (y % 2) * 0.5, 6.2 + y * 2.7, r[3])


def feather(c, r):
    c.poly([(4, 12), (4.5, 7), (9, 2.5), (14, 1.5), (13, 7), (8.5, 11.5)], r[2])
    c.poly([(4, 12), (4.5, 7), (9, 2.5), (14, 1.5)], r[4])
    c.line((2, 14), (12, 4), 0.7, r[0])


def bone(c, r):
    c.line((4.5, 11.5), (11.5, 4.5), 2.4, r[2])
    c.line((4.2, 11.2), (11.2, 4.2), 1, r[4])
    for x, y in ((3, 11), (5, 13), (11, 3), (13, 5)):
        c.poly(_disc(x, y, 1.9), r[3])


# clothes -----------------------------------------------------------------------------------------

def cloth(c, r):
    c.poly([(2, 5), (11, 3), (14, 6), (14, 12), (5, 14), (2, 11)], r[2])
    c.poly([(2, 5), (11, 3), (14, 6), (5, 8)], r[4])
    c.poly([(5, 8), (14, 6), (14, 12), (5, 14)], r[1])
    c.line((5, 11), (14, 9), 0.8, r[3])


def helmet(c, r):
    c.poly([(2.5, 13), (2.5, 7), (5, 3), (11, 3), (13.5, 7), (13.5, 13), (10.5, 13), (10.5, 9), (5.5, 9), (5.5, 13)], r[2])
    c.poly([(2.5, 13), (2.5, 7), (5, 3), (8, 3), (5.5, 9), (5.5, 13)], r[4])
    c.rect(3, 7.5, 13, 9, r[1])


def chest(c, r):
    c.poly([(1.5, 3), (5, 2), (8, 4), (11, 2), (14.5, 3), (14, 7.5), (12, 7.5), (12, 14.5), (4, 14.5), (4, 7.5), (2, 7.5)], r[2])
    c.poly([(1.5, 3), (5, 2), (8, 4), (8, 14.5), (4, 14.5), (4, 7.5), (2, 7.5)], r[3])
    c.rect(4, 11, 12, 12.5, r[0])
    c.rect(7.3, 4, 8.7, 11, r[1])


def legs(c, r):
    c.poly([(3.5, 1.5), (12.5, 1.5), (13, 14.5), (9.5, 14.5), (8, 6), (6.5, 14.5), (3, 14.5)], r[2])
    c.poly([(3.5, 1.5), (8, 1.5), (8, 6), (6.5, 14.5), (3, 14.5)], r[3])
    c.rect(3.5, 1.5, 12.5, 3.5, r[1])


def boots(c, r):
    for x in (1.5, 8.5):
        c.poly([(x + 1, 4), (x + 4, 4), (x + 4, 10), (x + 6, 11), (x + 6, 13.5), (x + 1, 13.5)], r[2])
        c.rect(x + 1, 4, x + 2.2, 13, r[4])
        c.rect(x + 1, 12.7, x + 6, 14, r[0])


def gloves(c, r):
    for x in (1.5, 8.5):
        c.rect(x + 1, 4, x + 5, 11, r[2])
        c.rect(x + 1, 4, x + 2, 11, r[4])
        c.rect(x + 5, 7, x + 6, 10, r[1])
        c.rect(x + 1, 11, x + 5, 14, r[1])


def glasses(c, r):
    c.rect(1, 5, 15, 6.5, HULL[3])
    for x in (4.2, 11.8):
        c.poly(_disc(x, 8, 3.4), HULL[3])
        c.poly(_disc(x, 8, 2.5), r[2])
        c.rect(x - 1.5, 6.6, x, 7.6, r[4])


def cart(c, r):
    c.poly([(1.5, 5), (14.5, 5), (13, 11), (3, 11)], r[2])
    c.poly([(1.5, 5), (14.5, 5), (14.2, 6.4), (1.8, 6.4)], r[4])
    c.poly([(3, 9.5), (13.4, 9.5), (13, 11), (3, 11)], r[1])
    for x in (5, 11):
        c.poly(_disc(x, 12, 2.2), HULL[1])
        c.poly(_disc(x, 12, 1), STEEL[4])


FORMS = {f.__name__: f for f in (
    capsule, cell, flask, bag, crate, pot, coil, ring, rotor, crystal, orb, pellets, bricks, lens, bulb, seeds, sapling,
    comb, frame, feather, bone, cloth, helmet, chest, legs, boots, gloves, glasses, cart)}
