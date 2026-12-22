"""The rest of a steelworks at full size: the converter, the slab caster and the coke ovens.

All stand on the ground with their fronts to the north. The caster hands its slabs on at the height and
depth where the plate mill (`pack_rigs_mill`) takes them."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin, swing
from pack_rigs_iron import FLOOR, cabinet
from pack_rigs_works import PASS, RUN, rail, rail_z

CONVERTER, CASTER, COKE = (14, 24, 12), (40, 16, 14), (30, 9, 10)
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
    cx, L, out = CX + BEND, 640, PASS
    r_in, r_out = MOULD - out, MOULD - out + 7  # the slab's two faces on the bow
    strand = [*bow(r_in, r_out, "hot", 0, 90, (S0, S1), 14, glow=True), box(cx, out - 7, S0, 440, out, S1, "ember", glow=True)]
    rolls, still = [], []
    for k in range(11):  # guide rolls either side of the bow
        a = math.radians(6 + 8 * k)
        for r in (r_in - 5.2, r_out + 5.2):
            x, y = cx - r * math.cos(a), MOULD - r * math.sin(a)
            rolls.append(group([drum("z", (x, y, 0), 5, (S0 - 4, S1 + 4), "steel", "bright", sides=10)], spin("z", (x, y, 0), 3 if r < r_in else -3)))
    for z in (S0 - 14, S1 + 5):  # the segments that hold them
        still += [*bow(r_in - 12, r_in - 3, "white", 3, 88, (z, z + 9), 7), *bow(r_out + 3, r_out + 12, "white", 3, 88, (z, z + 9), 7)]
        still += [box(cx - r_out - 16, MOULD - 4, z - 1, cx - r_in + 14, MOULD + 4, z + 10, "hazard", turn=("z", a, (cx, MOULD, 0))) for a in (12, 36, 60, 80)]
    for x in range(cx + 8, L - 4, 20):  # the run-out table
        rolls.append(group([drum("z", (x, out - 12.4, 0), 5.2, (S0 - 5, S1 + 5), "steel", "bright", sides=12)], spin("z", (x, out - 12.4, 0), -3)))
        still += [box(x - 5, 8, z, x + 5, out - 6, z + 6, "graphite") for z in (S0 - 11, S1 + 5)] + [drum("z", (x, out - 12.4, 0), 5, (S1 + 11, S1 + 27), "graphite", "vent", sides=10), box(x - 5, 0, S1 + 13, x + 5, out - 16, S1 + 26, "gray")]
    still += [box(cx, 0, S0 - 13, L, 10, S1 + 12, "graphite"), *[box(x, out - 4, S0 - 12, x + 16, out + 22, S0 - 5, "steel_rivet") for x in (232, 264)], *[box(x, out - 4, S1 + 5, x + 16, out + 22, S1 + 12, "steel_rivet") for x in (232, 264)],
              *[box(x, out + 18, S0 - 12, x + 16, out + 28, S1 + 12, "green_rivet") for x in (232, 264)]]
    for x in (240, 272):  # the straightening rolls that press from above
        rolls.append(group([drum("z", (x, out + 6, 0), 6, (S0 - 4, S1 + 4), "bright", "steel", sides=12)], spin("z", (x, out + 6, 0), 3)))
    # platform, its legs, the stairs along the front
    still += [box(*b, "steel_rivet", up="vent") for b in ((0, CAST - 6, 32, 60, CAST, 224), (60, CAST - 6, 32, 176, CAST, 78), (60, CAST - 6, 178, 176, CAST, 224), (150, CAST - 6, 78, 176, CAST, 178))]
    still += legs([(4, 36), (4, 124), (4, 210), (84, 36), (84, 210), (162, 36), (162, 210)], CAST - 6)
    still += [*rail(0, 160, 33, CAST), *rail(0, 176, 223, CAST), *rail_z(34, 222, 1, CAST), *rail_z(34, 222, 175, CAST), *braces(14, 84, 10, 150, 41), *braces(94, 162, 10, 150, 215)]
    still += [box(160 + 16 * k, CAST - 16 * (k + 1) - 6, 4, 176 + 16 * k, CAST - 16 * (k + 1), 31, "gray", up="vent") for k in range(9)] + [box(144, CAST - 6, 4, 160, CAST, 33, "steel_rivet", up="vent")]
    still += [box(160 + 16 * k + 7, CAST - 16 * (k + 1), 4.4, 160 + 16 * k + 8.4, CAST - 16 * (k + 1) + 17, 5.8, "brass") for k in range(9)] + [box(x, 0, 12, x + 6, h, 18, "steel_rivet") for x, h in ((148, 154), (196, 106), (244, 58))]
    # mould, tundish and its nozzle
    still += [box(CX - 18, MOULD - 14, S0 - 8, CX + 14, MOULD + 2, S1 + 8, "copper", up="graphite"), box(CX - 9, MOULD + 2, S0, CX + 5, MOULD + 2.6, S1, "hot", glow=True), box(CX - 30, 190, 84, CX + 26, 206, 172, "cast_rivet", up="graphite"), box(CX - 22, 206, 92, CX + 18, 206.6, 164, "hot", glow=True),
              *[box(CX + a, CAST, z, CX + a + 6, 190, z + 6, "hazard") for a in (-30, 20) for z in (80, 170)], *[drum("y", (CX - 2, 0, z), 3, (178, 190), "brick", sides=10) for z in (112, 144)]]
    # ladle turret: two ladles change places every other cast
    tower = (46, 0, 128)
    still += [drum("y", tower, 20, (0, 196), "white", "graphite", sides=18), drum("y", tower, 24, (190, 198), "steel", "bright", sides=18)]
    arm = [box(-1, 200, 118, 100, 210, 138, "hazard"), *ladle(CX, 128, 210, r=22, tall=40), *ladle(-6 + 14, 128, 210, r=20, tall=36, inside="soot")]
    still += [drum("y", (CX, 0, 128), 2.4, (206, 212), "brick", sides=8)]
    # the torch rides along with the slab while it cuts
    beat = 12
    torch = [box(392, out + 30, S0 - 20, 420, out + 42, S1 + 20, "hazard"), *[box(396, 8, z, 416, out + 30, z + 7, "steel_rivet") for z in (S0 - 22, S1 + 14)], box(398, out + 16, 122, 414, out + 30, 134, "red"), drum("y", (406, 0, 128), 1.6, (out + 2, out + 16), "copper", sides=8)]
    follow = curve(beat, [(0, 0), (7, 34), (9, 0), (beat, 0)], ease=True)
    slab = [box(312, out - 7, S0, 440, out, S1, "ember", glow=True)]
    marks = [group([box(cx + 30 * k, out, S0 + 6, cx + 30 * k + 8, out + .3, S1 - 6, "dull", glow=True)], slide((1, 0, 0), curve(6, [(0, 0), (6, 30)])), when=RUN) for k in range(6)]
    fire = [group([box(403, out - 8, 125, 409, out + 3, 131, "spark", glow=True)], slide((1, 0, 0), follow), shown((406, out, 128), beat, .5, 7), when=RUN)]
    return rig(CASTER, group(still + cabinet(320)), group(strand, when=RUN), group(arm), rolls, marks, fire, group(torch, slide((1, 0, 0), follow)),
               group(slab, slide((1, 0, 0), curve(beat, [(0, 0), (7, 34), (11, 200), (beat, 200)])), when=RUN), lamp(300, 0, 20), puffs((236, 90, 128), 40, 5, 4, 8, tex="puff", drift=(8, 0)))


def coke_ovens():
    """A battery of narrow ovens side by side: the car on top fills them, the one in front catches the glowing coke."""
    L, N, S, H = 480, 60, 140, 112
    doors = [24 + 30 * k for k in range(15)]
    still = [box(0, 0, N - 6, L, 14, S + 6, "stone"), box(0, 14, N, L, H - 10, S, "brick"), box(0, H - 10, N - 4, L, H, S + 4, "stone"), box(0, H - 14, N - 6, L, H - 10, S + 6, "steel_rivet")]
    for x in doors:
        for z0, z1 in ((N - 5, N), (S, S + 5)):
            still += [box(x - 7, 20, z0, x + 7, H - 18, z1, "graphite"), *[box(x - 9, y, z0 - 1 if z0 < N else z0, x + 9, y + 4, z1 if z0 < N else z1 + 1, "bright") for y in (32, 78)]]
        still += [box(x + 12, 14, z, x + 18, H, z + 6, "steel_rivet") for z in (N - 6, S)]
        still += [drum("y", (x, 0, S - 8), 5, (H, H + 20), "cast", "graphite", sides=10), *[drum("y", (x, 0, z), 4, (H, H + 1.6), "graphite", sides=10) for z in (84, 108)]]
    still += [drum("x", (0, H + 20, S + 4), 10, (0, L), "cast_rivet", "graphite", sides=14), *[box(0, H, z, L, H + 2.4, z + 2.4, "steel") for z in (76, 118)],
              *rail(0, L - 34, N - 2, H), *[box(L - 32, 0, N - 6 - 0, L, 16, N - 5, "stone")], *cabinet(240), *[box(0, 0, z, L, 3, z + 3, "steel") for z in (20, 42)]]
    # stairs up the east end of the front, against the wall
    still += [box(L - 16 * (k + 1), 0, 48, L - 16 * k, 16 * (k + 1), 59.5, "gray", up="vent") for k in range(7)]
    lap = 30
    larry = [box(20, H + 8, 72, 60, H + 14, 124, "hazard"), *[box(x, H + 14, 78, x + 14, H + 30, 118, "green") for x in (23, 43)], *[drum("z", (x, H + 5, 0), 4, (z, z + 3), "bright", "steel", sides=10) for x in (28, 52) for z in (75, 117)]]
    haul = curve(lap, [(0, 0), (4, 0), (12, 180), (16, 180), (24, 390), (26, 390), (lap, 0)], ease=True)
    car = [box(60, 8, 18, 128, 14, 47, "graphite"), box(60, 14, 18, 128, 36, 21, "steel_rivet"), box(60, 14, 44, 128, 30, 47, "steel_rivet"), box(60, 14, 21, 63, 32, 44, "steel_rivet"), box(125, 14, 21, 128, 32, 44, "steel_rivet"),
           *[drum("z", (x, 7, 0), 4.6, (z, z + 3), "bright", "steel", sides=10) for x in (72, 116) for z in (19, 41)]]
    run = curve(lap, [(0, 0), (8, 0), (13, 240), (17, 240), (24, 0), (lap, 0)], ease=True)
    glow = [box(64, 14, 21, 124, 30, 44, "ember", glow=True), *[box(68 + 14 * k, 28, 24 + 5 * (k % 2), 78 + 14 * k, 34, 36 + 5 * (k % 2), "fire", glow=True) for k in range(4)]]
    open_door = [box(77, 20, N - 5.4, 91, H - 18, N - 4.8, "fire", glow=True), box(78, 26, 42, 90, 44, N - 5, "ember", glow=True)]
    return rig(COKE, group(still), group(larry, slide((1, 0, 0), haul)), group(car, slide((1, 0, 0), run)), group(glow, slide((1, 0, 0), run), shown((94, 14, 32), lap, 3, 23), when=RUN),
               group(open_door, shown((84, 20, N - 5), lap, 1, 7.5), when=RUN), lamp(206, 0, 6), puffs((84, 96, 48), 40, 5, 5, 8, tex="smoke", drift=(8, -4)), puffs((354, H + 20, 100), 26, 4, 5, 6, tex="smoke", drift=(14, 0)))


RIGS = {"works_converter": converter, "works_slab_caster": caster, "works_coke_ovens": coke_ovens}
BLOCKS = {"works_converter": "works_converter", "works_slab_caster": "works_slab_caster", "works_coke_ovens": "works_coke_ovens"}
CELLS = "shape"
