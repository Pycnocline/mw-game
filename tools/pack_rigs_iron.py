"""The iron-making end of a steelworks at full size: a blast furnace thirty blocks tall and its three hot stoves.

Both stand on the ground with their fronts to the north. The furnace's west edge meets the east edge of the
stoves, where the hot blast main crosses at height `BLAST` and depth `MAIN`."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide
from pack_rigs_works import B, RUN, rail, rail_z

FURNACE, STOVES = (22, 30, 20), (21, 20, 12)
BLAST, MAIN = 150, 176  # middle of the hot blast main: height and depth
X, Z = 136, 176  # middle of the furnace
FLOOR = 64  # the casting floor, four blocks up
SLOPE = (352, 14, 306)  # where the skip bridge starts
RISE = 61  # its angle
FLIGHT = 460  # its length


def cabinet(home, deep=15):
    """Where the machine is wired up, under the floor at the home cell."""
    return [box(home + 1, 0, 1, home + 15, 27, deep, "white"), box(home + 3, 5, .4, home + 13, 13, 1, "vent_white"),
            box(home + 3, 16, .4, home + 13, 24, 1, "screen", glow=True)]


def shell(profile, tex):
    """A tapering body from (bottom, top, radius) courses, with a flange on every joint."""
    out = []
    for y0, y1, r in profile:
        out += [drum("y", (X, 0, Z), r, (y0, y1), tex, sides=24), drum("y", (X, 0, Z), r + 2, (y1 - 3, y1), "graphite", sides=24)]
    return out


def ring_deck(r, y, wide=22):
    """A round gallery with its handrail."""
    at = (X, 0, Z)
    posts = [box(X + (r + wide - 2) * math.cos(a) - .8, y, Z + (r + wide - 2) * math.sin(a) - .8, X + (r + wide - 2) * math.cos(a) + .8, y + 17, Z + (r + wide - 2) * math.sin(a) + .8, "brass")
             for a in (math.tau * k / 16 for k in range(16))]
    return [drum("y", at, r + wide, (y - 3, y), "vent", hollow=r - 2, sides=24), *posts,
            *[drum("y", at, r + wide - 1.2, (y + h, y + h + 1.4), "brass", hollow=r + wide - 2.8, sides=24) for h in (8, 16)]]


def casting_floor():
    """Where the iron is tapped: a floor over the ladle track, with a sand runner glowing down its middle."""
    slab = lambda x0, z0, x1, z1: box(x0, FLOOR - 6, z0, x1, FLOOR, z1, "steel_rivet", up="stone")
    legs = [box(x, 0, z, x + 8, FLOOR - 6, z + 8, "steel_rivet") for x in (2, 56, 152, 208, 278) for z in (4, 82)]
    floor = [slab(0, 0, 84, 92), slab(84, 0, 116, 8), slab(84, 44, 116, 92), slab(116, 0, 288, 92)]
    # stairs, one block a step, at the east end
    steps = [box(288 + 16 * k, 0, 20, 304 + 16 * k, FLOOR - 16 * (k + 1), 52, "gray", up="vent") for k in range(3)]
    half = [box(288 + 16 * k - 8, FLOOR - 16 * k - 16, 20, 288 + 16 * k, FLOOR - 16 * k - 8, 52, "gray", up="vent") for k in range(1, 3)]
    # the runner: from the tap hole north, then west to the hole over the ladle
    runner = [box(126, FLOOR, 22, 130, FLOOR + 6, 90, "brick"), box(142, FLOOR, 16, 146, FLOOR + 6, 90, "brick"),
              box(96, FLOOR, 16, 142, FLOOR + 6, 20, "brick"), box(96, FLOOR, 32, 126, FLOOR + 6, 36, "brick"),
              box(130, FLOOR, 20, 142, FLOOR + 1, 90, "soot"), box(96, FLOOR, 20, 130, FLOOR + 1, 32, "soot")]
    # the drill that opens the tap hole, swung aside on its post
    drill = [drum("y", (182, 0, 66), 7, (FLOOR, FLOOR + 30), "hazard", "graphite", sides=10), box(150, FLOOR + 22, 60, 190, FLOOR + 32, 72, "red", turn=("y", 24, (182, 0, 66))),
             drum("x", (0, FLOOR + 27, 66), 2, (112, 150), "bright", turn=("y", 24, (182, 0, 66)), sides=8)]
    return [*floor, *legs, *steps, *half, *runner, *drill, *rail(0, 288, 1.4, FLOOR), *rail_z(2, 90, 1, FLOOR), *rail(84, 116, 45, FLOOR), *rail_z(54, 90, 286, FLOOR), *cabinet(176)]


def ladles():
    """Cars waiting under the floor: one taking iron, one taking slag."""
    track = [box(0, 0, z, 170, 3, z + 3, "steel") for z in (16, 36)] + [box(x, 0, 12, x + 5, 1.5, 44, "darkwood") for x in range(2, 170, 14)]
    out = []
    for x, inside in ((100, "hot"), (42, "dull")):
        out += [box(x - 24, 6, 14, x + 24, 12, 42, "graphite"), *[drum("z", (x + d, 6, 0), 5, (z, z + 3), "bright", "steel", sides=12) for d in (-16, 16) for z in (13, 40)],
                drum("y", (x, 0, 28), 16, (12, 44), "cast_rivet", sides=16), drum("y", (x, 0, 28), 18, (40, 45), "cast", hollow=14, sides=16),
                drum("y", (x, 0, 28), 14, (43, 44.4), inside, glow=True, sides=16), *[box(x + d - 3, 26, 25, x + d + 3, 36, 31, "steel") for d in (-19, 19)]]
    return track + out


def dust_catcher():
    """The gas main comes down from the top and drops its dust in this vessel."""
    x, z = 304, 168
    at = (x, 0, z)
    return [*[box(x + a - 4, 0, z + b - 4, x + a + 4, 96, z + b + 4, "steel_rivet") for a in (-30, 30) for b in (-30, 30)],
            drum("y", at, 12, (28, 52), "graphite", sides=14), drum("y", at, 26, (52, 76), "gray", sides=18), drum("y", at, 44, (76, 196), "white", "graphite", sides=22),
            *[drum("y", at, 45.5, (y, y + 4), "steel", sides=22) for y in (80, 134, 190)], drum("y", at, 30, (196, 212), "white", "graphite", sides=18),
            drum("y", at, 15, (212, 404), "bright", "gray", sides=14), *[drum("y", at, 17, (y, y + 4), "graphite", sides=14) for y in (250, 310, 370)], box(x - 6, 22, z - 6, x + 6, 28, z + 6, "hazard")]


def top():
    """The bell and hopper where the skips tip, and the four gas pipes that join over it."""
    up = [(X + a, Z + b) for a in (-44, 44) for b in (-36, 36)]
    out = [drum("y", (X, 0, Z), 34, (396, 420), "cast_rivet", "graphite", sides=20), drum("y", (X, 0, Z), 22, (420, 432), "gray", sides=16), drum("y", (X, 0, Z), 36, (432, 446), "hazard", "graphite", hollow=24, sides=20)]
    for x, z in up:
        out += [drum("y", (x, 0, z), 10, (380, 450), "bright", "gray", sides=12), drum("y", (x, 0, z), 12, (404, 408), "graphite", sides=12)]
    return out + [drum("z", (X + 44, 452, 0), 11, (Z - 48, Z + 48), "bright", "gray", sides=12), drum("z", (X - 44, 452, 0), 11, (Z - 48, Z + 48), "bright", "gray", sides=12),
                  drum("x", (0, 452, Z - 8), 14, (X - 44, 304), "bright", "gray", sides=14), drum("y", (304, 0, Z - 8), 14.5, (404, 464), "bright", "gray", sides=14),
                  *[drum("x", (0, 452, Z - 8), 16, (x, x + 4), "graphite", sides=14) for x in (200, 270)]]


def tower():
    """Four legs that carry the galleries and the top, so the furnace itself bears nothing."""
    legs = [(X + a, Z + b) for a in (-112, 100) for b in (-88, 76)]
    out = [box(x, 0, z, x + 12, 400, z + 12, "steel_rivet") for x, z in legs]
    for y in (212, 300, 388):
        out += [box(X - 112, y, z, X + 112, y + 9, z + 10, "steel_rivet") for z in (Z - 87, Z + 77)] + [box(x, y, Z - 88, x + 10, y + 9, Z + 88, "steel_rivet") for x in (X - 111, X + 101)]
    # cross bracing on the two sides people see
    for z in (Z - 84, Z + 82):
        for y0, y1 in ((221, 300), (309, 388)):
            w, h = 200, y1 - y0
            deg = math.degrees(math.atan2(h, w))
            half = math.hypot(w, h) / 2
            mid = (X, (y0 + y1) / 2, z)
            out += [box(X - half, mid[1] - 2, z - 1.5, X + half, mid[1] + 2, z + 1.5, "gray", turn=("z", s * deg, mid)) for s in (1, -1)]
    return out


def blast_ring():
    """The hot blast main feeds a ring round the hearth; short bent pipes blow from it into the fire."""
    out = [drum("y", (X, 0, Z), 116, (BLAST - 12, BLAST + 12), "cast_rivet", "cast", hollow=98, sides=28), drum("x", (0, BLAST, MAIN), 14, (0, 24), "cast_rivet", "graphite", sides=16)]
    for k in range(16):
        deg = 360 * k / 16 + 11.25
        t = ("y", deg, (X, 0, Z))
        out += [box(X + 98, 112, Z - 4, X + 106, BLAST - 10, Z + 4, "copper", turn=t), box(X + 84, 108, Z - 4, X + 106, 117, Z + 4, "copper", turn=t), box(X + 106, 110.5, Z - 2, X + 107, 114.5, Z + 2, "spark", turn=t, glow=True)]
    return out


def skip_bridge():
    """The steep rails up the back that carry ore and coke to the top."""
    x, y, z = SLOPE
    t = ("z", -RISE, (x, y, z))
    out = [box(x - FLIGHT, y - 8, z + d, x, y - 2, z + d + 4, "steel_rivet", turn=t) for d in (-14, 10)]
    out += [box(x - FLIGHT, y - 2, z + d, x, y, z + d + 1.5, "bright", turn=t) for d in (-11, -3, 2, 10)]
    out += [box(x - k, y - 7, z - 14, x - k + 4, y - 3, z + 14, "gray", turn=t) for k in range(20, FLIGHT, 28)]
    # trestle, winch house at the foot and the tipping frame at the top
    out += [box(a, 0, z + d, a + 7, h, z + d + 5, "steel_rivet") for a, h in ((292, 100), (220, 230)) for d in (-15, 10)]
    out += [box(216, 0, 292, 280, 44, 318, "white", up="graphite"), box(226, 8, 318, 240, 34, 318.6, "gray"), box(250, 18, 318, 270, 34, 318.6, "light", glow=True)]
    return out + [box(X - 14, 400, Z + 30, X + 14, 408, z + 14, "steel_rivet"), *[box(X + d, 408, z - 6, X + d + 5, 466, z + 2, "steel_rivet") for d in (-14, 9)], drum("z", (X, 462, 0), 12, (z - 12, z + 8), "red", "graphite", sides=16)]


def skips():
    """Two cars on one rope: one climbs full while the other comes down empty."""
    x, y, z = SLOPE
    t = ("z", -RISE, (x, y, z))
    way = (-math.cos(math.radians(RISE)), math.sin(math.radians(RISE)), 0)
    out = []
    for d, keys in ((-7, [(0, 0), (2, 0), (12, 410), (14, 410), (24, 0)]), (6, [(0, 410), (2, 410), (12, 0), (14, 0), (24, 410)])):
        car = [box(x - 34, y + 2, z + d - 5, x - 6, y + 16, z + d + 6, "hazard", turn=t), box(x - 32, y + 15, z + d - 4, x - 8, y + 18, z + d + 5, "ore", turn=t),
               *[drum("z", (x - a, y + 2.4, 0), 2.4, (z + d - 6, z + d + 7), "graphite", turn=t, sides=8) for a in (12, 28)]]
        out.append(group(car, slide(way, curve(24, keys, ease=True))))
    return out


def tapping():
    """Iron running down the sand into the ladle while the furnace works."""
    still = [box(130, FLOOR + 1, 20, 142, FLOOR + 3, 92, "hot", glow=True), box(96, FLOOR + 1, 20, 130, FLOOR + 3, 32, "hot", glow=True), box(94, 44, 22, 97, FLOOR + 3, 30, "hot", glow=True),
             drum("z", (136, FLOOR + 8, 0), 6, (88, 93), "fire", glow=True, sides=10)]
    crust = [group([box(131 + 3 * k, FLOOR + 3, 80, 134 + 3 * k, FLOOR + 3.4, 88, "dull", glow=True)], slide((0, 0, -1), curve(3, [(0, 0), (3, 56)], phase=k)), when=RUN) for k in range(3)]
    crust += [group([box(118, FLOOR + 3, 21 + 4 * k, 126, FLOOR + 3.4, 24 + 4 * k, "dull", glow=True)], slide((-1, 0, 0), curve(2, [(0, 0), (2, 22)], phase=.7 * k)), when=RUN) for k in range(3)]
    return [group(still, when=RUN), *crust, *puffs((136, FLOOR + 16, 84), 60, 5, 5, 7, tex="smoke", drift=(6, -10)), *puffs((X, 448, Z), 28, 4, 6, 8, tex="puff", drift=(20, 4))]


def blast_furnace():
    body = [drum("y", (X, 0, Z), 100, (0, 40), "stone", sides=24), *shell([(40, 100, 84), (100, 124, 88), (124, 160, 92)], "steel_rivet"),
            *shell([(160, 206, 96), (206, 244, 90), (244, 282, 82), (282, 320, 74), (320, 358, 66), (358, 396, 58)], "cast_rivet")]
    hole = [box(122, FLOOR, 86, 150, FLOOR + 28, 96, "brick"), box(129, FLOOR + 2, 85, 143, FLOOR + 15, 86.4, "soot")]
    # cooling water: a riser every eighth of the way round
    pipes = [box(X + 90, 206, Z - 2, X + 94, 300, Z + 2, "copper", turn=("y", 45 * k + 22, (X, 0, Z))) for k in range(8)]
    rings = [*ring_deck(98, 206), *ring_deck(78, 294), *ring_deck(62, 384, 40)]
    lamps = lamp(170, FLOOR, 4)
    return rig(FURNACE, group([*body, *hole, *pipes, *rings, *casting_floor(), *ladles(), *dust_catcher(), *top(), *tower(), *blast_ring(), *skip_bridge()]), lamps, skips(), tapping())


def hot_stoves():
    """Three brick-filled towers that take turns heating the blast, joined by the mains front and back."""
    z, still = 112, []
    for k, x in enumerate((56, 168, 280)):
        at = (x, 0, z)
        still += [drum("y", at, 52, (0, 14), "stone", sides=22), drum("y", at, 46, (14, 262), "cast_rivet", "graphite", sides=22), drum("y", at, 49, (262, 270), "graphite", sides=22),
                  drum("y", at, 48, (270, 290), "white", sides=22), drum("y", at, 41, (290, 303), "white", sides=20), drum("y", at, 29, (303, 312), "white", sides=18), drum("y", at, 13, (312, 319), "graphite", sides=12),
                  *[drum("y", at, 47.4, (y, y + 4), "steel", sides=22) for y in (60, 108, 210)],
                  # burner and valves on the front, the outlet to the hot main behind
                  drum("z", (x, 44, 0), 12, (44, 70), "graphite", "cast", sides=14), drum("z", (x, 44, 0), 7, (34, 44), "red", "bright", sides=12), drum("y", (x, 0, 50), 7, (56, 116), "copper", sides=10),
                  drum("z", (x, BLAST, 0), 12, (150, MAIN), "cast_rivet", sides=14), drum("z", (x, BLAST, 0), 17, (158, 163), "red", "graphite", sides=14),
                  box(x - 1.5, 14, 64, x - .5, 262, 67, "gray"), box(x + 12, 14, 64, x + 13, 262, 67, "gray"), *[box(x - 1, y, 65, x + 12.5, y + 1.4, 66.4, "gray") for y in range(74, 262, 12)],
                  box(x + 22, 20, 60, x + 30, 40, 74, "white"), drum("z", (x + 26, 32, 0), 3, (59, 60), "gauge", sides=10)]
    still += [drum("x", (0, BLAST, MAIN), 14, (8, 336), "cast_rivet", "graphite", sides=16), *[drum("x", (0, BLAST, MAIN), 16, (x, x + 4), "graphite", sides=16) for x in (8, 112, 224, 326)],
              drum("x", (0, 116, 50), 9, (0, 336), "copper", "graphite", sides=12), drum("x", (0, 16, 40), 7, (0, 336), "bright", "graphite", sides=12),
              *[box(x - 4, 0, MAIN - 4, x + 4, BLAST - 12, MAIN + 4, "steel_rivet") for x in (12, 112, 224, 324)], *[box(x - 3, 0, 47, x + 3, 108, 53, "steel_rivet") for x in (4, 112, 224, 332)],
              # a gallery across all three, under the domes
              box(0, 252, 44, 336, 256, 68, "vent"), *rail(0, 336, 45, 256), *[box(x - 3, 236, 46, x + 3, 252, 68, "gray") for x in (24, 88, 136, 200, 248, 312)],
              box(0, 0, 0, 336, 2, 32, "stone"), *cabinet(160)]
    fires = [group([drum("z", (x, 44, 0), 5, (33, 34.4), "fire", glow=True, sides=10)], when=RUN) for x in (56, 168, 280)]
    return rig(STOVES, group(still), lamp(182, 2, 6), fires, *[puffs((x, 318, z), 26, 3, 5, 6, tex="puff", drift=(18, 0)) for x in (56, 280)])


RIGS = {"works_blast_furnace": blast_furnace, "works_hot_stoves": hot_stoves}
BLOCKS = {"works_blast_furnace": "works_blast_furnace", "works_hot_stoves": "works_hot_stoves"}
CELLS = "shape"
