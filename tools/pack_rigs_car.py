"""Full-size machines of the car plant that make bodies: press line, welding line, spray booth, drying oven.
One block is about a metre; bodies travel from west to east."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin, swing
from pack_rigs_chip import RUN, cabinet, console

LINK = 26  # length of both links of a body-shop robot


def body(x, y, z, tex, trim=None, open_top=False):
    """A car body on its sill at `y`, nose to the east: 60 long, 28 wide, 23 high. `trim` paints the roof."""
    top = trim or tex
    out = [box(x - 30, y, z - 13, x + 30, y + 3, z + 13, tex), box(x + 14, y + 3, z - 13, x + 30, y + 11, z + 13, tex), box(x - 30, y + 3, z - 13, x - 20, y + 12, z + 13, tex)]
    for s in (z - 14, z + 12):
        out += [box(x - 30, y + 1, s, x - 26, y + 12, s + 2, tex), box(x - 12, y + 1, s, x + 12, y + 12, s + 2, tex), box(x + 26, y + 1, s, x + 30, y + 11, s + 2, tex),
                box(x - 26, y + 8, s, x - 12, y + 12, s + 2, tex), box(x + 12, y + 8, s, x + 26, y + 11, s + 2, tex)]
        out += [box(a, y + 12, s + .3, a + 2, y + 21, s + 1.7, tex) for a in (x - 20, x - 2, x + 12)]
    if not open_top:
        out.append(box(x - 20, y + 21, z - 13.7, x + 14, y + 23, z + 13.7, top))
    return out


def reach(out, up, link=LINK):
    """Upper link, fore link and wrist angles that bring the wrist `out` in front and `up` above the shoulder."""
    far = math.hypot(out, up)
    lift, bend = math.degrees(math.atan2(up, out)), math.degrees(math.acos(far / 2 / link))
    upper, fore = lift + bend - 90, lift - bend
    return upper, fore - upper, -fore


def robot(x, z, face, poses, period, tool, tex="lamp_amber", foot=20):
    """A robot at (x, z) working towards `face` (-1 north, 1 south). `poses` is a list of (time, out, up);
    `tool` gets the wrist position at rest and returns the solids the wrist carries."""
    f = face
    shoulder, knee, wrist = (x, foot, z), (x, foot + LINK, z), (x, foot + LINK, z + f * LINK)
    turn = lambda n: curve(period, [(t, -f * reach(out, up)[n]) for t, out, up in poses], ease=True)
    upper, fore, hand = swing("x", shoulder, turn(0)), swing("x", knee, turn(1)), swing("x", wrist, turn(2))
    near = lambda a, b: (min(z + f * a, z + f * b), max(z + f * a, z + f * b))
    a, b = near(-6, LINK - 4)
    return [
        group([drum("y", (x, 0, z), 8, (3, 6), "graphite", sides=14), drum("y", (x, 0, z), 6, (6, foot - 4), tex, sides=14), box(x - 6, foot - 4, z - 4, x - 3.4, foot + 4, z + 4, tex),
               box(x + 3.4, foot - 4, z - 4, x + 6, foot + 4, z + 4, tex)]),
        group([box(x - 3, foot, z - 2.8, x + 3, foot + LINK, z + 2.8, tex), drum("x", (0, foot, z), 4.4, (x - 6.4, x + 6.4), "graphite", sides=14)], upper),
        group([drum("x", (0, foot + LINK, z), 4, (x - 4.6, x + 4.6), "graphite", sides=14), box(x - 2.4, foot + LINK - 2.4, a, x + 2.4, foot + LINK + 2.6, b, tex)], fore, upper),
        group([drum("x", (0, foot + LINK, z + f * LINK), 2.6, (x - 3, x + 3), "graphite", sides=12), *tool(x, foot + LINK, z + f * LINK)], hand, fore, upper),
    ]


def skids(xs, y, z, pitch, period, tex, trim=None):
    """Bodies on skids that step one pitch to the east each period."""
    out = []
    for x in xs:
        out += body(x, y + 3, z, tex, trim) + [box(x - 28, y, z + s, x + 28, y + 3, z + s + 2, "graphite") for s in (-9, 7)]
    return group(out, slide((1, 0, 0), curve(period, [(0, 0), (period * .75, 0), (period, pitch)], ease=True)))


def track(x0, x1, y, z):
    """A roller conveyor whose top is at `y`."""
    return [box(x0, 3, z - 12, x1, y - 2, z - 10, "gray"), box(x0, 3, z + 10, x1, y - 2, z + 12, "gray"), box(x0, y - 2, z - 13, x1, y - .4, z + 13, "graphite", up="belt"),
            *[drum("z", (x, y - 1.2, 0), 1.2, (z - 12.6, z + 12.6), "bright", sides=8) for x in range(int(x0) + 5, int(x1) - 2, 12)]]


def press_line():
    """A coil unrolls into three tall presses; a stack of panels grows at the end. 14 x 9 x 6."""
    z = 46
    solids = [box(0, 0, 0, 224, 3, 96, "graphite"), box(0, 3, 14, 224, 3.4, 16, "hazard"),
              *[box(20 - 8, 3, s, 20 + 8, 28, s + 5, "white") for s in (22, 65)],
              box(46, 3, 30, 200, 20, 62, "gray"), box(46, 20, 30, 200, 21, 62, "steel"), *cabinet(4, 3, 78, 60, 44, 94), box(16, 24, 77.4, 30, 34, 78.1, "screen", glow=True),
              box(204, 3, 28, 222, 8, 64, "timber"), box(60, 132, 34, 196, 138, 58, "gray"), *console(180, 26, 18), box(178, 3, 18, 193, 22, 26, "gray")]
    coil = lambda: [drum("z", (20, 30, 0), 17, (30, 62), "coil_across", "steel", hollow=5, sides=24)]
    moving = [group(coil(), spin("z", (20, 30, 46), -9), when=RUN), group(coil(), when=["idle", "fault"])]
    for k, x in enumerate((66, 112, 158)):
        solids += [box(x - 5, 3, s, x + 25, 124, s + 10, "green_rivet") for s in (18, 64)]
        solids += [box(x - 6, 112, 16, x + 26, 134, 76, "green_rivet"), box(x - 2, 21, 30, x + 22, 27, 62, "bright"), box(x - 4, 100, 15.4, x + 24, 104, 16.2, "cyan", glow=True),
                   drum("y", (x + 10, 0, z), 9, (134, 143), "steel", sides=16), box(x + 2, 62, 17.2, x + 18, 78, 18.2, "vent"), box(x, 118, 15, x + 20, 128, 16.4, "white")]
        down = slide((0, 1, 0), curve(4, [(0, 0), (.9, 0), (1.3, -30), (1.7, -30), (2.6, 0), (4, 0)], ease=True, phase=.35 * k))
        moving.append(group([box(x - 1, 58, 29, x + 21, 84, 63, "steel_rivet"), box(x + 1, 57.4, 31, x + 19, 58, 61, "bright"), drum("y", (x + 10, 0, z), 5, (84, 118), "bright", sides=12)], down))
    sheet = group([box(26, 27.2, 32, 60, 28, 60, "bright"), *[box(x - 15, 27.2, 33, x - 1, 28.4, 59, "bright") for x in (96, 142, 188)]])
    arms = [group([box(x - 2, 40, 40, x + 2, 43, 52, "lamp_amber"), box(x - 6, 37, 36, x + 6, 40, 56, "graphite")],
                  slide((1, 0, 0), curve(4, [(0, -7), (2, -7), (3, 7), (4, -7)], ease=True)), when=RUN) for x in (100, 146)]
    stack = [box(205 + .4 * (n % 2), 8 + 2 * n, 30, 221, 9.4 + 2 * n, 62, "bright") for n in range(7)]
    fresh = group([box(205, 22, 30, 221, 23.4, 62, "bright")], shown((213, 22, 46), 4, 2, 4), slide((0, 1, 0), curve(4, [(0, 8), (2, 8), (2.8, 0), (4, 0)])), when=RUN)
    hit = puffs((122, 28, 28), 6, 2, 4, 1.4, "puff", (2, 0))
    return rig((14, 9, 6), group(solids), moving, sheet, arms, group(stack), fresh, hit, lamp(60, 138, 40))


def weld_line():
    """Bare bodies step past six robots in a fenced cell, sparks at every tip. 16 x 6 x 8."""
    z, y, t = 64, 13, 6.0
    solids = [box(0, 0, 0, 256, 3, 128, "graphite"), *track(6, 250, y, z), *cabinet(6, 3, 110, 250, 40, 126), *[box(x, 20, 109.4, x + 14, 31, 110, "screen", glow=True) for x in (20, 84, 148, 212)],
              *[box(x, 3, 4, x + 2, 34, 6, "lamp_amber") for x in range(4, 253, 31)], box(4, 32, 4, 254, 34, 6, "lamp_amber"), box(4, 17, 4.6, 254, 18.4, 5.4, "lamp_amber"),
              *[box(x, 3, s, x + 4, 88, s + 4, "white") for x in (4, 126, 248) for s in (20, 104)], *[box(x, 84, 20, x + 4, 92, 108, "white") for x in (4, 126, 248)],
              *[box(0, 88, s, 256, 94, s + 4, "gray") for s in (30, 94)], *[box(x, 84, s, x + 90, 86, s + 5, "light", glow=True) for x in (18, 142) for s in (46, 78)]]
    # hanging cable tray and the gun transformers on it
    solids += [box(4, 80, 98, 252, 82, 106, "gray"), *[drum("x", (0, 83, s), 1, (6, 250), c, sides=8) for s, c in ((100, "copper"), (103, "graphite"))]]
    gun = lambda x, h, s: [box(x - 1.4, h - 9, s - 1.4, x + 1.4, h - 2, s + 1.4, "graphite"), box(x - .8, h - 13, s - .8, x + .8, h - 9, s + .8, "copper")]
    moving = [skids((44, 124, 204), y, z, 80, t, "steel")]
    for k, x in enumerate((44, 124, 204)):
        for f, base in ((1, 26), (-1, 100)):
            p = [(0, 26, 30), (.6 + .15 * k, 24, 24), (1.4, 24, 24), (1.8, 25, 29), (2.3, 26, 21), (3.2, 26, 21), (3.9, 26, 30), (t, 26, 30)]
            moving += robot(x + 8 * f, base, f, p, t, gun)
            spot = (x + 8 * f, 33, z - 14 * f)
            moving += [group([box(spot[0] - 2, 32, spot[2] - 2, spot[0] + 2, 36, spot[2] + 2, "light", glow=True)], shown(spot, t, a, b), when=RUN) for a, b in ((.9, 1.3), (2.4, 3.1))]
            moving += puffs(spot, 9, 3, 1.5, 1.1, "spark", (5, 0))
    return rig((16, 6, 8), group(solids), moving, lamp(126, 94, 34))


def booth(size, solids, x0, x1, z0, z1, top, tex="white"):
    """Roof, back wall, sill and glazed front frame shared by the spray booth and the oven."""
    w = size[0] * 16
    solids += [box(0, 0, 0, w, 3, size[2] * 16, "graphite"), box(x0, 3, z1 - 3, x1, top, z1, tex), box(x0, top, z0, x1, top + 6, z1, tex), box(x0, 3, z0, x1, 11, z0 + 3, tex),
               box(x0, top - 4, z0 - .5, x1, top - 2, z0 + .4, "cyan", glow=True)]
    solids += [box(x, 11, z0, x + 2, top, z0 + 3, "steel") for x in range(x0, x1 + 1, 32) if x + 2 <= x1 + 2]


def spray_booth():
    """A lit booth where four robots lay paint on slow-moving bodies; ducts and paint drums outside. 14 x 7 x 7."""
    z, y, t = 60, 14, 6.0
    solids = []
    booth((14, 7, 7), solids, 8, 214, 18, 98, 78)
    solids += [*track(2, 222, y, z), *[box(8, h, 94.4, 214, h + 2, 95.2, "light", glow=True) for h in (24, 44, 64)], *[box(x, 76, 36, x + 40, 78, 84, "light", glow=True) for x in (18, 68, 118, 168)],
               *[drum("y", (x, 0, 58), 12, (84, 98), "steel_rivet", sides=18) for x in (40, 182)], drum("x", (0, 98, 58), 9, (40, 182), "steel_rivet", sides=16), box(96, 84, 40, 126, 108, 78, "gray"), box(100, 90, 39.4, 122, 104, 40.2, "vent_white"),
               *cabinet(150, 3, 99, 214, 60, 111), *console(196, 28, 18)]
    for n, c in enumerate(("white", "red", "green", "lamp_amber", "white")):
        solids += [drum("y", (20 + 17 * n, 0, 105), 7, (3, 24), c, "graphite", sides=14), drum("y", (20 + 17 * n, 0, 105), 1, (24, 70), "copper", sides=8)]
    solids.append(drum("x", (0, 70, 105), 1.4, (18, 92), "copper", sides=8))
    # curtains at both ends
    solids += [box(x, 11, z0, x + 2, 78, z1, "white") for x in (8, 212) for z0, z1 in ((21, 42), (78, 95))]
    solids += [box(x, 48, 42 + 6 * n, x + 1, 78, 47.4 + 6 * n, "graphite") for x in (9, 212) for n in range(6)]
    bell = lambda x, h, s: [drum("y", (x, 0, s), 1.6, (h - 8, h - 2), "steel", sides=10), drum("y", (x, 0, s), 2.6, (h - 11, h - 8), "bright", sides=12)]
    moving = [skids((36, 116, 196), y, z, 80, 12, "white", "red")]
    for k, x in enumerate((62, 150)):
        for f, base in ((1, 28), (-1, 90)):
            p = [(0, 20, 34), (1, 14, 30), (2, 24, 32), (3, 14, 28), (4, 24, 34), (5, 16, 30), (t, 20, 34)]
            moving += robot(x + 6 * f, base, f, p, t, bell, "white", 22)
            moving += puffs((x + 6 * f, 44, base + 20 * f), -10, 5, 1.6, 3, "puff", (3, 0))
    return rig((14, 7, 7), group(solids), moving, lamp(110, 108, 60))


def drying_oven():
    """A long insulated tunnel with glowing heaters, burners on the roof and a stack. 16 x 5 x 6."""
    z, y = 48, 14
    solids = []
    booth((16, 5, 6), solids, 24, 232, 10, 86, 58)
    solids += [*track(2, 254, y, z), box(26, 64, 14, 230, 67, 82, "graphite"), *cabinet(24, 3, 87, 96, 50, 95), *console(214, 26, 10)]
    for x in (44, 108, 172):
        solids += [box(x, 67, 30, x + 36, 82, 66, "gray"), box(x + 4, 70, 29.4, x + 32, 79, 30.2, "vent_white"), drum("y", (x + 18, 0, 48), 6, (82, 93), "steel", "soot", sides=14)]
    solids += [box(x, h, 10, x + 26, h + 12, 12, "white") for x in range(28, 220, 32) for h in (42,)]
    solids += [box(x, 40, 13 + 8 * n, x + 1, 58, 20 + 8 * n, "graphite") for x in (25, 230) for n in range(9)]
    heat = [group([box(x, h, 82, x + 26, h + 4, 83.2, "hot", glow=True) for x in range(28, 220, 32)], when=RUN) for h in (20, 32, 44)]
    cold = group([box(x, h, 82, x + 26, h + 4, 83.2, "dull") for x in range(28, 220, 32) for h in (20, 32, 44)], when=["idle", "fault"])
    fans = [group([box(x + 8, 92.4, 47, x + 28, 93.2, 49, "graphite"), box(x + 17, 92.4, 38, x + 19, 93.2, 58, "graphite")], spin("y", (x + 18, 93, 48), 1.2), when=RUN) for x in (44, 108, 172)]
    warm = [p for x in (44, 172) for p in puffs((x + 18, 92, 48), 3, 3, 4, 4, "puff", (6, 0))]
    return rig((16, 5, 6), group(solids), skids((8 + 32, 120, 200), y, z, 80, 16, "white", "red"), heat, cold, fans, warm, lamp(232, 58, 80))


RIGS = {"car_press": press_line, "car_welder": weld_line, "car_sprayer": spray_booth, "car_oven": drying_oven}
BLOCKS = {"car_press_t4": "car_press", "car_welder_t4": "car_welder", "car_sprayer_t4": "car_sprayer", "car_oven_t4": "car_oven"}
CELLS = "shape"
