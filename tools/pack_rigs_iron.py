"""The iron-making end of a steelworks at full size, as separate pieces that stand against each other.

All stand on the ground with their fronts to the north. The furnace is the middle one. Its casting floor
lies along its front and the hot stoves in a row off its west side, three blocks further forward, so that the
hot blast main (height `BLAST`) runs straight in. Off its east side the skip hoist reaches the middle of the
top (`HOIST` blocks back), and the dust catcher behind it takes the gas main (`GAS` blocks back)."""
import math

from pack_rig_kit import box, curve, drum, group, ladder, lamp, puffs, rig, ring_rail, slide
from pack_rigs_works import RUN, rail, rail_z

FURNACE, CASTING, HOIST_SIZE, CATCHER, STOVE = (15, 30, 15), (15, 6, 6), (14, 30, 5), (6, 30, 6), (7, 20, 12)
HOIST, GAS = 5, 10  # how far behind the furnace's front the two eastern pieces start, in blocks
BLAST, MAIN = 150, 168  # middle of the hot blast main: height, and depth at the stoves
X, Z = 120, 120  # middle of the furnace
FLOOR = 64  # the casting floor, four blocks up
TOP = 462  # the gas main over the furnace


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


def casting_house():
    """Where the iron is tapped: a floor over the ladle track, with a sand runner glowing down its middle."""
    slab = lambda x0, z0, x1, z1: box(x0, FLOOR - 6, z0, x1, FLOOR, z1, "steel_rivet", up="stone")
    legs = [box(x, 0, z, x + 8, FLOOR - 6, z + 8, "steel_rivet") for x in (2, 44, 136, 182) for z in (4, 84)]
    floor = [slab(0, 0, 68, 96), slab(68, 0, 100, 8), slab(68, 44, 100, 96), slab(100, 0, 192, 96)]
    # stairs, one block a step, at the east end
    steps = [box(192 + 16 * k, 0, 20, 208 + 16 * k, FLOOR - 16 * (k + 1), 52, "gray", up="vent") for k in range(3)]
    half = [box(192 + 16 * k - 8, FLOOR - 16 * k - 16, 20, 192 + 16 * k, FLOOR - 16 * k - 8, 52, "gray", up="vent") for k in range(1, 3)]
    # the runner: from the furnace north, then west to the hole over the ladle
    runner = [box(110, FLOOR, 36, 114, FLOOR + 6, 96, "brick"), box(126, FLOOR, 16, 130, FLOOR + 6, 96, "brick"),
              box(80, FLOOR, 16, 126, FLOOR + 6, 20, "brick"), box(80, FLOOR, 32, 114, FLOOR + 6, 36, "brick"),
              box(114, FLOOR, 20, 126, FLOOR + 1, 96, "soot"), box(80, FLOOR, 20, 114, FLOOR + 1, 32, "soot")]
    # the drill that opens the tap hole, swung aside on its post
    swung = ("y", 24, (166, 0, 70))
    drill = [drum("y", (166, 0, 70), 7, (FLOOR, FLOOR + 30), "hazard", "graphite", sides=10), box(134, FLOOR + 22, 64, 174, FLOOR + 32, 76, "red", turn=swung), drum("x", (0, FLOOR + 27, 70), 2, (96, 134), "bright", turn=swung, sides=8)]
    rails = [*rail(0, 192, 1.4, FLOOR), *rail_z(2, 94, 1, FLOOR), *rail(68, 100, 45, FLOOR), *rail_z(54, 94, 190, FLOOR)]
    molten = [box(114, FLOOR + 1, 20, 126, FLOOR + 3, 96, "hot", glow=True), box(80, FLOOR + 1, 20, 114, FLOOR + 3, 32, "hot", glow=True), box(78, 44, 22, 81, FLOOR + 3, 30, "hot", glow=True)]
    crust = [group([box(115 + 3 * k, FLOOR + 3, 84, 118 + 3 * k, FLOOR + 3.4, 92, "dull", glow=True)], slide((0, 0, -1), curve(3, [(0, 0), (3, 60)], phase=k)), when=RUN) for k in range(3)]
    crust += [group([box(102, FLOOR + 3, 21 + 4 * k, 110, FLOOR + 3.4, 24 + 4 * k, "dull", glow=True)], slide((-1, 0, 0), curve(2, [(0, 0), (2, 22)], phase=.7 * k)), when=RUN) for k in range(3)]
    return rig(CASTING, group([*floor, *legs, *steps, *half, *runner, *drill, *rails, *cabinet(112), *ladles()]), lamp(150, FLOOR, 4), group(molten, when=RUN), crust, *puffs((90, FLOOR + 6, 26), 30, 4, 4, 5, tex="smoke", drift=(2, -4)))


def ladles():
    """Cars waiting under the floor: one taking iron, one taking slag."""
    track = [box(0, 0, z, 190, 3, z + 3, "steel") for z in (16, 36)] + [box(x, 0, 12, x + 5, 1.5, 44, "darkwood") for x in range(12, 112, 14)]
    out = []
    for x, inside in ((84, "hot"), (26, "dull")):
        out += [box(x - 24, 6, 14, x + 24, 12, 42, "graphite"), *[drum("z", (x + d, 6, 0), 5, (z, z + 3), "bright", "steel", sides=12) for d in (-16, 16) for z in (13, 40)],
                drum("y", (x, 0, 28), 16, (12, 44), "cast_rivet", sides=16), drum("y", (x, 0, 28), 18, (40, 45), "cast", hollow=14, sides=16),
                drum("y", (x, 0, 28), 14, (43, 44.4), inside, glow=True, sides=16), *[box(x + d - 3, 26, 25, x + d + 3, 36, 31, "steel") for d in (-19, 19)]]
    return track + out


def dust_catcher():
    """The gas main comes down from the furnace top and drops its dust in this vessel."""
    x, z = 48, 48
    at = (x, 0, z)
    still = [*[box(x + a - 4, 0, z + b - 4, x + a + 4, 96, z + b + 4, "steel_rivet") for a in (-34, 34) for b in (-34, 34)],
             drum("y", at, 12, (28, 52), "graphite", sides=14), drum("y", at, 26, (52, 76), "gray", sides=18), drum("y", at, 44, (76, 196), "white", "graphite", sides=22),
             *[drum("y", at, 45.5, (y, y + 4), "steel", sides=22) for y in (80, 134, 190)], drum("y", at, 26, (196, 212), "white", "graphite", sides=18),
             drum("y", at, 15, (212, TOP + 14), "bright", "gray", sides=14), *[drum("y", at, 17, (y, y + 4), "graphite", sides=14) for y in (250, 310, 370, 430)], drum("x", (0, TOP, z), 14, (0, x), "bright", "gray", sides=14), drum("x", (0, TOP, z), 16, (0, 4), "graphite", sides=14),
             # the dust valve, the wagon under it and a ladder up the front
             box(x - 7, 22, z - 7, x + 7, 28, z + 7, "hazard"), box(x - 22, 5, z - 16, x + 22, 18, z + 16, "green_rivet", up="soot"), *[box(0, 0, z + d, 96, 3, z + d + 3, "steel") for d in (-14, 11)],
             *[drum("z", (x + d, 5, 0), 4, (z - 18, z + 18), "bright", "steel", sides=10) for d in (-14, 14)],
             # and a rail round its shoulder, where the ladder ends
             *ladder(24, 1.2, 0, 196.4), box(22, 194, 2.6, 40, 196.4, 14, "gray"), *ring_rail(x, z, 43, 196, rail="brass", post="brass", gates=(240,)), *cabinet(48)]
    dust = [group([box(x - 2, 18, z - 2, x + 2, 23, z + 2, "soot")], when=RUN)]
    return rig(CATCHER, group(still), lamp(88, 96, 14), dust, *puffs((x, 20, z), 8, 3, 3, 4, tex="smoke", drift=(3, -3)))


def top():
    """The bell and hopper the skips tip into, down a chute from the east, and the four gas pipes that join over it."""
    up = [(X + a, Z + b) for a in (-44, 44) for b in (-36, 36)]
    out = [drum("y", (X, 0, Z), 34, (396, 416), "cast_rivet", "graphite", sides=20), drum("y", (X, 0, Z), 22, (416, 426), "gray", sides=16), drum("y", (X, 0, Z), 30, (426, 440), "hazard", "graphite", hollow=20, sides=20)]
    chute = ("z", 7, (240, 430, 0))
    out += [box(128, 424, Z - 14, 240, 428, Z + 14, "graphite", turn=chute), *[box(128, 428, z, 240, 442, z + 3, "steel_rivet", turn=chute) for z in (Z - 17, Z + 14)], *[box(x, 384, z, x + 7, 424, z + 5, "steel_rivet") for x in (196, 230) for z in (Z - 14, Z + 9)]]
    for x, z in up:
        out += [drum("y", (x, 0, z), 10, (380, TOP), "bright", "gray", sides=12), drum("y", (x, 0, z), 12, (404, 408), "graphite", sides=12)]
    far = GAS * 16 + 48
    return out + [drum("z", (X + a, TOP, 0), 11, (Z - 48, far + 10), "bright", "gray", sides=12) for a in (-44, 44)] + [
        drum("x", (0, TOP, far), 14, (X - 54, 240), "bright", "gray", sides=14), *[drum("x", (0, TOP, far), 16, (x, x + 4), "graphite", sides=14) for x in (110, 236)]]


def tower():
    """Four legs that carry the galleries and the top, so the furnace itself bears nothing."""
    legs = [(X + a, Z + b) for a in (-112, 100) for b in (-100, 88)]
    out = [box(x, 0, z, x + 12, 400, z + 12, "steel_rivet") for x, z in legs]
    for y in (212, 300, 388):
        out += [box(X - 112, y, z, X + 112, y + 9, z + 10, "steel_rivet") for z in (Z - 99, Z + 89)] + [box(x, y, Z - 100, x + 10, y + 9, Z + 100, "steel_rivet") for x in (X - 111, X + 101)]
    # cross bracing on the two sides people see
    for z in (Z - 96, Z + 94):
        for y0, y1 in ((221, 300), (309, 388)):
            w, h = 200, y1 - y0
            deg = math.degrees(math.atan2(h, w))
            half = math.hypot(w, h) / 2
            mid = (X, (y0 + y1) / 2, z)
            out += [box(X - half, mid[1] - 2, z - 1.5, X + half, mid[1] + 2, z + 1.5, "gray", turn=("z", s * deg, mid)) for s in (1, -1)]
    return out


def blast_ring():
    """The hot blast main feeds a ring round the hearth; short bent pipes blow from it into the fire."""
    out = [drum("y", (X, 0, Z), 116, (BLAST - 12, BLAST + 12), "cast_rivet", "cast", hollow=98, sides=28), drum("x", (0, BLAST, Z), 14, (0, 24), "cast_rivet", "graphite", sides=16)]
    for k in range(16):
        deg = 360 * k / 16 + 11.25
        t = ("y", deg, (X, 0, Z))
        out += [box(X + 98, 112, Z - 4, X + 106, BLAST - 10, Z + 4, "copper", turn=t), box(X + 84, 108, Z - 4, X + 106, 117, Z + 4, "copper", turn=t), box(X + 106, 110.5, Z - 2, X + 107, 114.5, Z + 2, "spark", turn=t, glow=True)]
    return out


def skip_hoist():
    """Steep rails that carry ore and coke to the furnace top. Bins at the foot fill two cars on one rope:
    one climbs full while the other comes down empty."""
    x, y, z = 204, 16, 40
    end = (22, 444)
    rise = math.degrees(math.atan2(end[1] - y, x - end[0]))
    long = math.hypot(end[1] - y, x - end[0])
    t = ("z", -rise, (x, y, z))
    out = [box(x - long, y - 8, z + d, x, y - 2, z + d + 4, "steel_rivet", turn=t) for d in (-14, 10)]
    out += [box(x - long, y - 2, z + d, x, y, z + d + 1.5, "bright", turn=t) for d in (-11, -3, 2, 10)]
    out += [box(x - k, y - 7, z - 14, x - k + 4, y - 3, z + 14, "gray", turn=t) for k in range(20, int(long), 28)]
    # the trestle: two pairs of legs with crossed bars, and the tipping frame with its rope wheels
    out += [box(a, 0, z + d, a + 8, h, z + d + 6, "steel_rivet") for a, h in ((4, 440), (84, 262)) for d in (-20, 14)]
    out += [box(4, h, z + d, 92, h + 6, z + d + 5, "steel_rivet") for h in (84, 170, 254) for d in (-19, 14)] + [box(a, h, z - 18, a + 6, h + 6, z + 18, "steel_rivet") for a, hs in ((5, (84, 170, 254, 340, 420)), (85, (84, 170, 254))) for h in hs]
    for z1 in (z - 17, z + 17):
        for h0, h1 in ((90, 170), (176, 254)):
            mid = (48, (h0 + h1) / 2, z1)
            half, deg = math.hypot(76, h1 - h0) / 2, math.degrees(math.atan2(h1 - h0, 76))
            out += [box(48 - half, mid[1] - 1.6, z1 - 1.2, 48 + half, mid[1] + 1.6, z1 + 1.2, "gray", turn=("z", s * deg, mid)) for s in (1, -1)]
    out += [box(a, 440, z + d, a + 5, 478, z + d + 4, "steel_rivet") for a in (2, 40) for d in (-20, 16)] + [box(0, 474, z - 20, 46, 478, z + 20, "green_rivet"), box(0, 430, z - 17, 26, 434, z + 17, "graphite")]
    out += [drum("z", (34, 462, 0), 9, (z + d, z + d + 5), "red", "graphite", sides=16) for d in (-9, 4)]
    # winch house under the bridge
    out += [box(16, 0, 14, 80, 46, 66, "white", up="graphite"), box(24, 8, 13.4, 38, 34, 14, "gray"), box(48, 20, 13.4, 72, 36, 14, "light", glow=True), box(30, 46, 24, 66, 54, 56, "gray"), *[drum("y", (k, 0, 40), 7, (54, 56), "vent", sides=12) for k in (38, 58)]]
    # weigh bins on legs either side of the foot, and the pit the cars rest in
    for z0, inside in ((1, "ore"), (59, "soot")):
        out += [box(152, 40, z0, 214, 78, z0 + 20, "green_rivet"), box(155, 74, z0 + 3, 211, 79, z0 + 17, inside), box(170, 28, z0 + 4, 196, 40, z0 + 16, "graphite"), *[box(a, 0, z0 + b, a + 5, 40, z0 + b + 5, "steel_rivet") for a in (152, 209) for b in (0, 15)]]
    out += [box(146, 0, 22, 222, 4, 58, "stone"), box(214, 4, 22, 222, 26, 58, "hazard"), box(94, 0, 10, 150, 2, 70, "stone")]
    way = (-math.cos(math.radians(rise)), math.sin(math.radians(rise)), 0)
    cars, far = [], long - 48
    for d, keys in ((-7, [(0, 0), (2, 0), (12, far), (14, far), (24, 0)]), (6, [(0, far), (2, far), (12, 0), (14, 0), (24, far)])):
        car = [box(x - 34, y + 2, z + d - 5, x - 6, y + 16, z + d + 6, "hazard", turn=t), box(x - 32, y + 15, z + d - 4, x - 8, y + 18, z + d + 5, "ore", turn=t),
               *[drum("z", (x - a, y + 2.4, 0), 2.4, (z + d - 6, z + d + 7), "graphite", turn=t, sides=8) for a in (12, 28)]]
        cars.append(group(car, slide(way, curve(24, keys, ease=True))))
    return rig(HOIST_SIZE, group(out + cabinet(112)), lamp(140, 2, 12), cars, *puffs((20, 440, z), 16, 3, 4, 5, tex="smoke", drift=(-6, 4)))


def blast_furnace():
    body = [drum("y", (X, 0, Z), 100, (0, 40), "stone", sides=24), *shell([(40, 100, 84), (100, 124, 88), (124, 160, 92)], "steel_rivet"),
            *shell([(160, 206, 96), (206, 244, 90), (244, 282, 82), (282, 320, 74), (320, 358, 66), (358, 396, 58)], "cast_rivet")]
    # the tap hole, and the strip of floor and runner that meets the casting floor
    hole = [box(X - 14, FLOOR, 28, X + 14, FLOOR + 28, 42, "brick"), box(X - 7, FLOOR + 2, 27, X + 7, FLOOR + 15, 28.4, "soot"), box(X - 72, FLOOR - 6, 0, X + 72, FLOOR, 44, "steel_rivet", up="stone"),
            *[box(X + d, 0, 1, X + d + 8, FLOOR - 6, 9, "steel_rivet") for d in (-70, -30, 22, 62)], *[box(X + d, FLOOR, 0, X + d + 4, FLOOR + 6, 28, "brick") for d in (-10, 6)], box(X - 6, FLOOR, 0, X + 6, FLOOR + 1, 28, "soot"),
            *rail_z(0, 44, X - 71, FLOOR), *rail_z(0, 44, X + 71, FLOOR)]
    # cooling water: a riser every eighth of the way round
    pipes = [box(X + 90, 206, Z - 2, X + 94, 300, Z + 2, "copper", turn=("y", 45 * k + 22, (X, 0, Z))) for k in range(8)]
    rings = [*ring_deck(98, 206, 20), *ring_deck(78, 294), *ring_deck(62, 384, 40)]
    iron = [box(X - 6, FLOOR + 1, 0, X + 6, FLOOR + 3, 28, "hot", glow=True), drum("z", (X, FLOOR + 8, 0), 6, (25, 30), "fire", glow=True, sides=10)]
    return rig(FURNACE, group([*body, *hole, *pipes, *rings, *top(), *tower(), *blast_ring(), *cabinet(112, 12)]), lamp(X + 40, FLOOR, 6), group(iron, when=RUN),
               *puffs((X, FLOOR + 16, 20), 60, 5, 5, 7, tex="smoke", drift=(6, -10)), *puffs((X, 440, Z), 28, 4, 6, 8, tex="puff", drift=(20, 4)))


def hot_stove():
    """A brick-filled tower that heats the blast. The mains run its full width, so stoves in a row share them."""
    x, z = 56, 108
    at = (x, 0, z)
    still = [drum("y", at, 52, (0, 14), "stone", sides=22), drum("y", at, 46, (14, 262), "cast_rivet", "graphite", sides=22), drum("y", at, 49, (262, 270), "graphite", sides=22),
             drum("y", at, 48, (270, 290), "white", sides=22), drum("y", at, 41, (290, 303), "white", sides=20), drum("y", at, 29, (303, 312), "white", sides=18), drum("y", at, 13, (312, 319), "graphite", sides=12),
             *[drum("y", at, 47.4, (y, y + 4), "steel", sides=22) for y in (60, 108, 210)],
             # burner and valves on the front, the outlet to the hot main behind
             drum("z", (x, 44, 0), 12, (44, 66), "graphite", "cast", sides=14), drum("z", (x, 44, 0), 7, (34, 44), "red", "bright", sides=12), drum("y", (x, 0, 50), 7, (56, 116), "copper", sides=10),
             drum("x", (0, BLAST, MAIN), 14, (0, 112), "cast_rivet", "graphite", sides=16), *[drum("x", (0, BLAST, MAIN), 16, (a, a + 4), "graphite", sides=16) for a in (0, 108)], drum("x", (0, BLAST, MAIN), 19, (x - 3, x + 3), "red", "graphite", sides=16),
             drum("x", (0, 116, 50), 9, (0, 112), "copper", "graphite", sides=12), drum("x", (0, 16, 40), 7, (0, 112), "bright", "graphite", sides=12),
             *[box(a, 0, MAIN + 2, a + 8, BLAST - 12, MAIN + 10, "steel_rivet") for a in (0, 104)], *[box(a, 0, 47, a + 5, 108, 53, "steel_rivet") for a in (0, 107)],
             *ladder(84, 26.6, 2, 256),
             box(x + 22, 20, 56, x + 30, 40, 72, "white"), drum("z", (x + 26, 32, 0), 3, (55, 56), "gauge", sides=10),
             # a gallery under the dome, out over the mains so that the ladder runs clear in front of them
             box(0, 252, 28, 112, 256, 66, "vent"), *rail(0, 82, 29, 256), *rail(99.4, 112, 29, 256), *[box(a, 236, 30, a + 6, 252, 66, "gray") for a in (21, 85)], box(0, 0, 0, 112, 2, 32, "stone"), *cabinet(48)]
    fire = group([drum("z", (x, 44, 0), 5, (33, 34.4), "fire", glow=True, sides=10)], when=RUN)
    return rig(STOVE, group(still), lamp(74, 2, 6), fire, *puffs((x, 318, z), 26, 3, 5, 6, tex="puff", drift=(18, 0)))


RIGS = {"works_blast_furnace": blast_furnace, "works_skip_hoist": skip_hoist, "works_casting_house": casting_house, "works_dust_catcher": dust_catcher, "works_hot_stove": hot_stove}
BLOCKS = {name: name for name in RIGS}
CELLS = "shape"
