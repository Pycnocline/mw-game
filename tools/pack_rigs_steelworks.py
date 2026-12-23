"""The rest of a steelworks at full size, as separate pieces: the converter and the ladle furnace beside it,
the slab caster and the cutting table that carries on from it, and the coke ovens by the section.

All stand on the ground with their fronts to the north, in that order from west to east. The ladle cars run
on through the converter and the ladle furnace; the slab leaves the caster at the height and depth where the
cutting table, and after it the plate mill (`pack_rigs_mill`), takes it."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin, swing
from pack_rigs_iron import FLOOR, cabinet
from pack_rigs_works import PASS, RUN, rail, rail_z

CONVERTER, REFINER, CASTER, CUTTER, COKE = (14, 24, 12), (10, 14, 12), (19, 16, 14), (21, 7, 13), (10, 9, 10)
HEAT = 24  # seconds from charge to charge
VX, VY, VZ = 112, 152, 112  # the converter's trunnions
S0, S1 = 96, 160  # the slab as the plate mill takes it
MOULD, BEND = 176, 120  # height of the caster's mould and radius of its bow
CX = 100  # where the steel goes down
CAST = 160  # the casting platform


def legs(spots, high, tex="steel_rivet", wide=10):
    return [box(x, 0, z, x + wide, high, z + wide, tex) for x, z in spots]


def braces(x0, x1, y0, y1, z):
    """A crossed pair of bars filling a bay."""
    w, h = x1 - x0, y1 - y0
    half, deg, mid = math.hypot(w, h) / 2, math.degrees(math.atan2(h, w)), ((x0 + x1) / 2, (y0 + y1) / 2, z)
    return [box(mid[0] - half, mid[1] - 2, z - 1.5, mid[0] + half, mid[1] + 2, z + 1.5, "gray", turn=("z", s * deg, mid)) for s in (1, -1)]


def ladle(x, z, y, r=22, tall=40, inside="hot"):
    """An open ladle standing at height `y`, brim full."""
    at = (x, 0, z)
    return [drum("y", at, r - 2, (y, y + tall), "cast_rivet", sides=18), drum("y", at, r, (y + tall - 6, y + tall + 2), "cast", hollow=r - 5, sides=18), drum("y", at, r, (y + 14, y + 18), "steel", sides=18),
            drum("y", at, r - 5, (y + tall, y + tall + 1), inside, glow=True, sides=16), *[drum("x", (0, y + 26, z), 4, (x + a, x + a + 6), "bright", sides=10) for a in (-r - 4, r - 2)]]


def converter():
    """A pear-shaped vessel on trunnions in a tower: the lance blows from above, then the vessel tips its steel out."""
    at = (VX, 0, VZ)
    pear = [(94, 104, 26), (104, 116, 36), (116, 176, 42), (176, 188, 36), (188, 200, 29)]
    vessel = [drum("y", at, r, (a, b), "cast_rivet", "graphite", sides=22) for a, b, r in pear]
    vessel += [drum("y", at, 24, (200, 212), "graphite", hollow=18, sides=20), drum("y", at, 18, (203, 205), "hot", glow=True, sides=16), drum("y", at, 46, (144, 160), "steel_rivet", hollow=40, sides=22),
               drum("x", (0, VY, VZ), 11, (VX - 66, VX + 66), "bright", "graphite", sides=14)]
    tilt = swing("x", (0, VY, VZ), curve(HEAT, [(0, 0), (14.5, 0), (16.5, -98), (20.5, -106), (23, 0), (HEAT, 0)], ease=True))
    pull = curve(HEAT, [(0, 90), (1.5, 0), (12.5, 0), (14, 90), (HEAT, 90)], ease=True)
    lance = [drum("y", at, 3, (196, 372), "copper", sides=10), drum("y", at, 4.5, (192, 197), "bright", sides=10), box(VX - 9, 340, VZ - 8, VX + 9, 350, VZ + 30, "hazard")]
    frame = [(2, 58), (212, 58), (2, 172), (212, 172)]
    still = [*legs(frame, 384), *[box(0, y, z, 224, y + 9, z + 10, "steel_rivet") for y in (226, 300, 374) for z in (58, 172)], *[box(x, y, 60, x + 10, y + 9, 180, "steel_rivet") for y in (226, 300, 374) for x in (2, 212)],
             *braces(12, 212, 309, 374, 63), *braces(12, 212, 235, 300, 177), *braces(12, 212, 309, 374, 177),
             # bearings, their pedestals and the tilting drive
             *[box(x, 0, 92, x + 22, VY - 10, 132, "white") for x in (24, 178)], *[box(x, VY - 14, 94, x + 18, VY + 16, 130, "graphite") for x in (26, 180)],
             drum("x", (0, VY, VZ), 25, (204, 212), "steel", "bright", sides=20), drum("x", (0, VY - 6, 150), 12, (178, 206), "cyan", "vent", sides=14), box(178, FLOOR, 138, 206, VY - 16, 162, "gray"),
             # the hood that swallows the flame and its duct over the roof
             *[box(VX - 34 + 3 * k, 222 + 12 * k, VZ - 30 + 3 * k, VX + 34 - 3 * k, 234 + 12 * k, VZ + 34 - 3 * k, "bright" if k % 2 else "steel_rivet") for k in range(4)],
             drum("y", (VX, 0, VZ + 4), 21, (270, 334), "bright", "gray", sides=18), box(VX - 20, 318, VZ, VX + 20, 346, 188, "steel_rivet"), drum("y", (VX + 62, 0, 150), 17, (238, 384), "white", "graphite", sides=18), box(VX + 14, 322, 134, VX + 70, 342, 166, "steel_rivet"),
             # rails for the lance carriage
             *[box(VX + a, 350, VZ + 22, VX + a + 4, 384, VZ + 28, "gray") for a in (-12, 8)], box(VX - 34, 366, VZ + 14, VX - 8, 382, VZ + 40, "green"),
             # working floor round the pouring pit, stairs at the east end
             *[box(*b, "steel_rivet", up="vent") for b in ((0, FLOOR - 6, 0, 74, FLOOR, 92), (74, FLOOR - 6, 0, 190, FLOOR, 16), (150, FLOOR - 6, 16, 190, FLOOR, 92), (190, FLOOR - 6, 48, 224, FLOOR, 92))],
             *[box(192, 0, 16 * k, 224, 16 * (k + 1), 16 * k + 16, "gray", up="vent") for k in range(3)], *legs([(2, 2), (66, 2), (152, 2), (66, 80)], FLOOR - 6, wide=8),
             *rail(0, 190, 1.4, FLOOR), *rail(74, 150, 17, FLOOR), *rail_z(18, 90, 73, FLOOR), *rail_z(18, 90, 151, FLOOR), *rail_z(2, 90, 1, FLOOR), *rail_z(2, 48, 189, FLOOR), *cabinet(112),
             # the ladle car
             *[box(0, 0, z, 224, 3, z + 3, "steel") for z in (34, 60)], box(VX - 32, 5, 26, VX + 32, 12, 70, "graphite"), *[drum("z", (VX + d, 6, 0), 5, (z, z + 3), "bright", "steel", sides=12) for d in (-22, 22) for z in (26, 67)], *ladle(VX, 48, 12, r=21, tall=32)]
    flame = [group([box(VX - 11, 206, VZ - 11, VX + 11, 224, VZ + 11, "fire", glow=True)], shown((VX, 206, VZ), HEAT, 2, 12.5), when=RUN), group([box(VX - 16, 206, VZ - 7, VX + 16, 218, VZ + 7, "ember", glow=True)], shown((VX, 206, VZ), HEAT, 2.5, 12), spin("y", at, 3), when=RUN)]
    pour = group([box(VX - 4, 44, 45, VX + 4, 140, 52, "hot", glow=True)], shown((VX, 44, 48), HEAT, 17, 20.6), when=RUN)
    return rig(CONVERTER, group(still), group(vessel, tilt), group(lance, slide((0, 1, 0), pull)), flame, pour, lamp(40, FLOOR, 5),
               sparks((VX, 48, 48), HEAT, 17.6, 26, count=10, life=1.2, up=26), sparks((VX, 48, 48), HEAT, 19, 22, count=8, life=1.1, up=20), puffs((VX + 62, 384, 150), 30, 4, 5, 8, tex="smoke", drift=(18, 4)))


def ladle_furnace():
    """Three graphite rods come down through a lid and boil the steel in its ladle until the mix is right."""
    x, z, t = 80, 48, 16
    still = [*[box(0, 0, a, 160, 3, a + 3, "steel") for a in (34, 60)], box(x - 32, 5, 26, x + 32, 12, 70, "graphite"), *[drum("z", (x + d, 6, 0), 5, (a, a + 3), "bright", "steel", sides=12) for d in (-22, 22) for a in (26, 67)], *ladle(x, z, 12, r=21, tall=32),
             # portal over the track, with a walkway round it
             *legs([(2, 2), (148, 2), (2, 84), (148, 84)], 120), *[box(0, 112, a, 160, 122, a + 10, "steel_rivet") for a in (2, 84)], *[box(a, 112, 2, a + 10, 122, 94, "steel_rivet") for a in (2, 148)],
             *[box(*b, "steel_rivet", up="vent") for b in ((0, 90, 76, 160, 96, 112), (0, 90, 0, 34, 96, 76), (126, 90, 0, 160, 96, 76))], *rail(0, 34, 1.4, 96), *rail(126, 160, 1.4, 96), *rail_z(2, 76, 33, 96), *rail_z(2, 76, 127, 96), *rail(34, 126, 77, 96),
             # the mast the rods hang from
             box(x - 34, 0, 100, x + 34, 14, 128, "graphite"), *[drum("y", (x + d, 0, 114), 6, (14, 206), "bright", "graphite", sides=12) for d in (-26, 0, 26)], box(x - 36, 200, 104, x + 36, 212, 124, "hazard"), box(x - 36, 120, 103, x + 36, 130, 126, "steel_rivet"),
             # transformer house behind, its bushings and the bus bars
             box(6, 0, 132, 154, 116, 190, "white", up="graphite"), *[box(6 + 37 * k, 8, 131.2, 36 + 37 * k, 40, 132, "vent_white") for k in range(4)], box(6, 100, 131, 154, 106, 132, "red"), box(58, 48, 131, 102, 84, 132, "screen", glow=True),
             *[drum("y", (x + d, 0, 148), 5, (116, 136), "brick", "bright", sides=10) for d in (-26, 0, 26)], *[box(12 + 72 * k, 116, 164, 76 + 72 * k, 128, 186, "gray", up="vent") for k in range(2)],
             # alloy hoppers that feed the ladle
             *[box(6, 122, 6 + 26 * k, 34, 158, 28 + 26 * k, "green_rivet") for k in range(3)], *[box(12, 158, 10 + 26 * k, 28, 160, 24 + 26 * k, c) for k, c in enumerate(("soot", "ore", "dull"))], box(30, 112, 40, x - 12, 116, 48, "gray", turn=("z", -24, (30, 112, 44))),
             # stairs would block the track: a caged ladder instead
             *[box(153 + d, 0, 0.4, 154 + d, 112, 1.4, "gray") for d in (-9, 4)], *[box(144, y, .6, 158, y + 1.2, 1.3, "gray") for y in range(6, 90, 10)], *cabinet(80, 12)]
    dip = slide((0, 1, 0), curve(t, [(0, 42), (2, 0), (12, 0), (14, 42), (t, 42)], ease=True))
    lid = group([drum("y", (x, 0, z), 23, (47, 53), "cast_rivet", "graphite", sides=18), drum("y", (x, 0, z), 15, (53, 58), "copper", "brick", sides=16), *[box(x + a - 2, 53, z + b - 2, x + a + 2, 112, z + b + 2, "bright") for a in (-19, 15) for b in (-8, 8)]],
                slide((0, 1, 0), curve(t, [(0, 20), (1.6, 0), (12.6, 0), (14, 20), (t, 20)], ease=True)))
    rods = []
    for k, (a, b) in enumerate(((-7, 4), (0, -8), (7, 4))):
        jig = slide((0, 1, 0), curve(1.6, [(0, 0), (.5, 1.6), (1, -.8), (1.6, 0)], phase=.5 * k))
        post = x + (a > 0) * 26 - (a < 0) * 26
        rods.append(group([drum("y", (x + a, 0, z + b), 3, (46, 128), "graphite", "soot", sides=10), box(min(x + a, post) - 5, 120, z + b - 4, max(x + a, post) + 5, 127, z + b + 4, "copper"), box(post - 5, 120, z + b, post + 5, 127, 120, "copper"), box(post - 8, 114, 105, post + 8, 134, 123, "hazard")], jig, dip))
    arc = [group([box(x - 9, 45, z - 9, x + 9, 48, z + 9, "spark", glow=True)], shown((x, 46, z), t, 2, 12), when=RUN)]
    return rig(REFINER, group(still), lamp(140, 122, 90), lid, rods, arc, sparks((x, 50, z), t, 3, 30, count=8, life=1.1, up=14), sparks((x, 50, z), t, 7, 28, count=8, life=1.1, up=12), *puffs((x, 60, z), 50, 5, 4, 6, tex="smoke", drift=(8, -6)))


def bow(r0, r1, tex, start, end, wide, n, glow=False):
    """A curved bar between two radii about the bow's centre, from angle `start` to `end` (degrees below level)."""
    cx, out = CX + BEND, []
    for k in range(n):
        a = start + (end - start) * (k + .5) / n
        half = math.radians((end - start) / n) * r1 / 2 + .3
        out.append(box(cx - r1, MOULD - half, wide[0], cx - r0, MOULD + half, wide[1], tex, turn=("z", a, (cx, MOULD, 0)), glow=glow))
    return out


def caster():
    """Steel goes in at the top as a liquid and comes out at the bottom as a slab, bent level on the way."""
    cx, L, out = CX + BEND, 304, PASS
    r_in, r_out = MOULD - out, MOULD - out + 7  # the slab's two faces on the bow
    strand = [*bow(r_in, r_out, "hot", 0, 90, (S0, S1), 14, glow=True), box(cx, out - 7, S0, L, out, S1, "ember", glow=True)]
    rolls, still = [], []
    for k in range(11):  # guide rolls either side of the bow
        a = math.radians(6 + 8 * k)
        for r in (r_in - 5.2, r_out + 5.2):
            x, y = cx - r * math.cos(a), MOULD - r * math.sin(a)
            rolls.append(group([drum("z", (x, y, 0), 5, (S0 - 4, S1 + 4), "steel", "bright", sides=10)], spin("z", (x, y, 0), 3 if r < r_in else -3)))
    for z in (S0 - 14, S1 + 5):  # the segments that hold them
        still += [*bow(r_in - 12, r_in - 3, "white", 3, 88, (z, z + 9), 7), *bow(r_out + 3, r_out + 12, "white", 3, 88, (z, z + 9), 7)]
        still += [box(cx - r_out - 16, MOULD - 4, z - 1, cx - r_in + 14, MOULD + 4, z + 10, "hazard", turn=("z", a, (cx, MOULD, 0))) for a in (12, 36, 60, 80)]
    more, beds = run_out(cx + 8, L)
    rolls += more
    still += [*beds, box(cx, 0, S0 - 13, L, 10, S1 + 12, "graphite"), *[box(x, out - 4, S0 - 12, x + 16, out + 22, S0 - 5, "steel_rivet") for x in (232, 264)], *[box(x, out - 4, S1 + 5, x + 16, out + 22, S1 + 12, "steel_rivet") for x in (232, 264)],
              *[box(x, out + 18, S0 - 12, x + 16, out + 28, S1 + 12, "green_rivet") for x in (232, 264)]]
    for x in (240, 272):  # the straightening rolls that press from above
        rolls.append(group([drum("z", (x, out + 6, 0), 6, (S0 - 4, S1 + 4), "bright", "steel", sides=12)], spin("z", (x, out + 6, 0), 3)))
    # platform, its legs, the stairs along the front
    still += [box(*b, "steel_rivet", up="vent") for b in ((0, CAST - 6, 32, 60, CAST, 224), (60, CAST - 6, 32, 176, CAST, 78), (60, CAST - 6, 178, 176, CAST, 224), (150, CAST - 6, 78, 176, CAST, 178))]
    still += legs([(4, 36), (4, 124), (4, 210), (84, 36), (84, 210), (162, 36), (162, 210)], CAST - 6)
    still += [*rail(0, 160, 33, CAST), *rail(0, 176, 223, CAST), *rail_z(34, 222, 1, CAST), *rail_z(34, 222, 175, CAST), *braces(14, 84, 10, 150, 41), *braces(94, 162, 10, 150, 215)]
    still += [box(160 + 16 * k, CAST - 16 * (k + 1) - 6, 4, 176 + 16 * k, CAST - 16 * (k + 1), 31, "gray", up="vent") for k in range(9)] + [box(144, CAST - 6, 4, 160, CAST, 33, "steel_rivet", up="vent")]
    still += [box(160 + 16 * k + 7, CAST - 16 * (k + 1), 4.4, 160 + 16 * k + 8.4, CAST - 16 * (k + 1) + 17, 5.8, "brass") for k in range(9)] + [box(x, 0, 12, x + 6, h, 18, "steel_rivet") for x, h in ((162, 138), (196, 106), (244, 58))]
    # mould, tundish and its nozzle
    still += [box(CX - 18, MOULD - 14, S0 - 8, CX + 14, MOULD + 2, S1 + 8, "copper", up="graphite"), box(CX - 9, MOULD + 2, S0, CX + 5, MOULD + 2.6, S1, "hot", glow=True), box(CX - 30, 190, 84, CX + 26, 206, 172, "cast_rivet", up="graphite"), box(CX - 22, 206, 92, CX + 18, 206.6, 164, "hot", glow=True),
              *[box(CX + a, CAST, z, CX + a + 6, 190, z + 6, "hazard") for a in (-30, 20) for z in (80, 170)], *[drum("y", (CX - 2, 0, z), 3, (178, 190), "brick", sides=10) for z in (112, 144)]]
    # ladle turret: two ladles change places every other cast
    tower = (46, 0, 128)
    still += [drum("y", tower, 20, (0, 196), "white", "graphite", sides=18), drum("y", tower, 24, (190, 198), "steel", "bright", sides=18)]
    arm = [box(-1, 200, 118, 100, 210, 138, "hazard"), *ladle(CX, 128, 210, r=22, tall=40), *ladle(-6 + 14, 128, 210, r=20, tall=36, inside="soot")]
    still += [drum("y", (CX, 0, 128), 2.4, (206, 212), "brick", sides=8)]
    marks = [group([box(cx + 14 * k, out, S0 + 6, cx + 14 * k + 6, out + .3, S1 - 6, "dull", glow=True)], slide((1, 0, 0), curve(3, [(0, 0), (3, 14)])), when=RUN) for k in range(5)]
    return rig(CASTER, group(still + cabinet(144)), group(strand, when=RUN), group(arm), rolls, marks, lamp(290, 10, 40), puffs((236, 90, 128), 40, 5, 4, 8, tex="puff", drift=(8, 0)))


def run_out(x0, x1):
    """Driven rolls that carry the slab from `x0` to `x1`, and the bearings and motors they stand on."""
    rolls, still = [], []
    for x in range(x0, x1 - 2, 20):
        rolls.append(group([drum("z", (x, PASS - 12.4, 0), 5.2, (S0 - 5, S1 + 5), "steel", "bright", sides=12)], spin("z", (x, PASS - 12.4, 0), -3)))
        still += [box(x - 4, 8, z, x + 4, PASS - 6, z + 6, "graphite") for z in (S0 - 11, S1 + 5)] + [drum("z", (x, PASS - 12.4, 0), 5, (S1 + 11, S1 + 27), "graphite", "vent", sides=10), box(x - 4, 0, S1 + 13, x + 4, PASS - 16, S1 + 26, "gray")]
    return rolls, still


def cutting_table():
    """The slab never stops: a torch clamps on, rides along while it cuts, then lets go and runs back for the next."""
    L, out, beat = CUTTER[0] * 16, PASS, 12
    rolls, still = run_out(4, L)
    still += [box(0, 0, S0 - 13, L, 10, S1 + 12, "graphite"),
              # walkway along the front with its stairs, and the operator's cabin over it
              box(32, 26, 30, L, 32, 66, "steel_rivet", up="vent"), *legs([(40, 34), (130, 34), (220, 34), (310, 34)], 26, wide=6), *rail(32, L, 31.4, 32), box(16, 0, 30, 32, 16, 66, "gray", up="vent"), box(24, 16, 30, 32, 24, 66, "gray", up="vent"),
              box(216, 32, 34, 296, 40, 64, "white"), box(216, 40, 34, 296, 64, 36, "white"), *[box(a, 40, 34, a + 3, 72, 64, "white") for a in (216, 293)], box(219, 46, 62, 293, 70, 63, "light", glow=True), box(213, 72, 32, 299, 78, 66, "gray"), box(226, 40, 50, 286, 48, 58, "graphite", up="screen"),
              # a light gate over the far end
              *[box(312, 0, z, 324, 100, z + 10, "steel_rivet") for z in (S0 - 26, S1 + 30)], box(311, 98, S0 - 28, 325, 110, S1 + 42, "hazard"), *[box(314, 95, z, 322, 98, z + 20, "light", glow=True) for z in (84, 118, 152)],
              # gas bottles that feed the torch, and its rails
              *[drum("y", (58 + 13 * k, 0, 196), 5.4, (0, 46), c, "bright", sides=12) for k, c in enumerate(("cyan", "cyan", "cyan", "red", "red", "red"))], box(50, 20, 189, 132, 24, 191, "gray"), *[box(24, 0, z, 164, 8, z + 7, "steel") for z in (S0 - 21, S1 + 32)], *cabinet(160)]
    torch = [box(88, out + 30, S0 - 20, 116, out + 42, S1 + 39, "hazard"), *[box(92, 8, z, 112, out + 30, z + 7, "steel_rivet") for z in (S0 - 21, S1 + 32)], box(94, out + 16, 122, 110, out + 30, 134, "red"), drum("y", (102, 0, 128), 1.6, (out + 2, out + 16), "copper", sides=8)]
    follow = curve(beat, [(0, 0), (7, 34), (9, 0), (beat, 0)], ease=True)
    strand = [box(0, out - 7, S0, 136, out, S1, "ember", glow=True)]
    slab = [box(8, out - 7, S0, 136, out, S1, "ember", glow=True)]
    fire = [group([box(99, out - 8, 125, 105, out + 3, 131, "spark", glow=True)], slide((1, 0, 0), follow), shown((102, out, 128), beat, .5, 7), when=RUN)]
    return rig(CUTTER, group(still), group(strand, when=RUN), rolls, fire, group(torch, slide((1, 0, 0), follow)), lamp(200, 32, 44),
               group(slab, slide((1, 0, 0), curve(beat, [(0, 0), (7, 34), (11, 200), (beat, 200)])), when=RUN), sparks((102, out, 128), beat, 2, 20, count=8, life=.8, up=9), sparks((112, out, 128), beat, 4.5, 20, count=8, life=.8, up=9))


def coke_ovens():
    """A section of five narrow ovens; sections stand end to end. The car on top fills them, the one in front catches the glowing coke."""
    L, N, S, H = 160, 60, 140, 112
    doors = [16 + 32 * k for k in range(5)]
    still = [box(0, 0, N - 6, L, 14, S + 6, "stone"), box(0, 14, N, L, H - 10, S, "brick"), box(0, H - 10, N - 4, L, H, S + 4, "stone"), box(0, H - 14, N - 6, L, H - 10, S + 6, "steel_rivet")]
    for x in doors:
        for z0, z1 in ((N - 5, N), (S, S + 5)):
            still += [box(x - 7, 20, z0, x + 7, H - 18, z1, "graphite"), *[box(x - 9, y, z0 - 1 if z0 < N else z0, x + 9, y + 4, z1 if z0 < N else z1 + 1, "bright") for y in (32, 78)]]
        still += [box(x + 13, 14, z, x + 19, H, z + 6, "steel_rivet") if x < 140 else box(x + 10, 14, z, x + 16, H, z + 6, "steel_rivet") for z in (N - 6, S)]
        still += [drum("y", (x, 0, S - 8), 5, (H, H + 20), "cast", "graphite", sides=10), *[drum("y", (x, 0, z), 4, (H, H + 1.6), "graphite", sides=10) for z in (84, 108)]]
    still += [drum("x", (0, H + 20, S + 4), 10, (0, L), "cast_rivet", "graphite", sides=14), *[box(0, H, z, L, H + 2.4, z + 2.4, "steel") for z in (76, 118)],
              *rail(0, L, N - 2, H), *cabinet(80), *[box(0, 0, z, L, 3, z + 3, "steel") for z in (20, 42)]]
    lap = 30
    larry = [box(20, H + 8, 72, 60, H + 14, 124, "hazard"), *[box(x, H + 14, 78, x + 14, H + 30, 118, "green") for x in (23, 43)], *[drum("z", (x, H + 5, 0), 4, (z, z + 3), "bright", "steel", sides=10) for x in (28, 52) for z in (75, 117)]]
    haul = curve(lap, [(0, 0), (4, 0), (9, 32), (13, 32), (18, 64), (22, 64), (lap, 0)], ease=True)
    car = [box(14, 8, 18, 82, 14, 47, "graphite"), box(14, 14, 18, 82, 36, 21, "steel_rivet"), box(14, 14, 44, 82, 30, 47, "steel_rivet"), box(14, 14, 21, 17, 32, 44, "steel_rivet"), box(79, 14, 21, 82, 32, 44, "steel_rivet"),
           *[drum("z", (x, 7, 0), 4.6, (z, z + 3), "bright", "steel", sides=10) for x in (26, 70) for z in (19, 41)]]
    run = curve(lap, [(0, 0), (8, 0), (13, 74), (17, 74), (24, 0), (lap, 0)], ease=True)
    glow = [box(18, 14, 21, 78, 30, 44, "ember", glow=True), *[box(22 + 14 * k, 28, 24 + 5 * (k % 2), 32 + 14 * k, 34, 36 + 5 * (k % 2), "fire", glow=True) for k in range(4)]]
    open_door = [box(41, 20, N - 5.4, 55, H - 18, N - 4.8, "fire", glow=True), box(42, 26, 42, 54, 44, N - 5, "ember", glow=True)]
    return rig(COKE, group(still), group(larry, slide((1, 0, 0), haul)), group(car, slide((1, 0, 0), run)), group(glow, slide((1, 0, 0), run), shown((48, 14, 32), lap, 3, 23), when=RUN),
               group(open_door, shown((48, 20, N - 5), lap, 1, 7.5), when=RUN), lamp(110, 0, 6), puffs((48, 96, 48), 40, 5, 5, 8, tex="smoke", drift=(8, -4)), puffs((112, H + 20, 100), 26, 4, 5, 6, tex="smoke", drift=(14, 0)))


RIGS = {"works_converter": converter, "works_ladle_furnace": ladle_furnace, "works_slab_caster": caster, "works_slab_cutter": cutting_table, "works_coke_oven": coke_ovens}
BLOCKS = {name: name for name in RIGS}
CELLS = "shape"
