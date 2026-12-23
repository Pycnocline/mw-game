"""Work stations of the car plant that make bodies: press, welding, spray cell, oven cell. One block is about a metre;
both ends of a station are open, so a row of the same kind reads as one line."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin, swing
from pack_rigs_chip import RUN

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


def track(x0, x1, y, z):
    """A roller conveyor whose top is at `y`."""
    return [box(x0, 3, z - 12, x1, y - 2, z - 10, "gray"), box(x0, 3, z + 10, x1, y - 2, z + 12, "gray"), box(x0, y - 2, z - 13, x1, y - .4, z + 13, "graphite", up="belt"),
            *[drum("z", (x, y - 1.2, 0), 1.2, (z - 12.6, z + 12.6), "bright", sides=8) for x in range(int(x0) + 5, int(x1) - 2, 12)]]


def raised(top, period, down=-44):
    """The lift every station shares: work comes up through the floor, stays, and sinks away again."""
    return slide((0, 1, 0), curve(period, [(0, down), (.9, 0), (top, 0), (period - .4, down), (period, down)], ease=True))


def press_stand():
    """One stamping press over its bed; arms at both sides hand the sheet on. 5 x 9 x 6."""
    x, z, t = 30, 46, 4.0
    solids = [box(0, 0, 0, 80, 3, 96, "graphite"), box(0, 3, 14, 80, 3.4, 16, "hazard"), box(0, 3, 30, 80, 20, 62, "gray"), box(0, 20, 30, 80, 21, 62, "steel"),
              box(0, 132, 34, 80, 138, 58, "gray"), box(0, 3, 82, 80, 9, 92, "gray"), box(6, 9, 80, 22, 40, 92, "gray"), box(9, 22, 79.4, 19, 34, 80.2, "vent")]
    solids += [box(x - 5, 3, s, x + 25, 124, s + 10, "green_rivet") for s in (18, 64)]
    solids += [box(x - 6, 112, 16, x + 26, 134, 76, "green_rivet"), box(x - 2, 21, 30, x + 22, 27, 62, "bright"), box(x - 4, 100, 15.4, x + 24, 104, 16.2, "cyan", glow=True),
               drum("y", (x + 10, 0, z), 9, (134, 143), "steel", sides=16), box(x + 2, 62, 17.2, x + 18, 78, 18.2, "vent"), box(x, 118, 15, x + 20, 128, 16.4, "white")]
    down = slide((0, 1, 0), curve(t, [(0, 0), (.9, 0), (1.3, -30), (1.7, -30), (2.6, 0), (t, 0)], ease=True))
    ram = group([box(x - 1, 58, 29, x + 21, 84, 63, "steel_rivet"), box(x + 1, 57.4, 31, x + 19, 58, 61, "bright"), drum("y", (x + 10, 0, z), 5, (84, 118), "bright", sides=12)], down)
    flat = group([box(1, 27.2, 33, 17, 28, 59, "bright")], slide((1, 0, 0), curve(t, [(0, 31), (2.6, 31), (2.7, 0), (3.2, 0), (t, 31)], ease=True)), shown((9, 27, z), t, 2.7, t + 1.3))
    made = group([box(32, 27.2, 33, 48, 30, 59, "bright")], slide((1, 0, 0), curve(t, [(0, 0), (2.7, 0), (3.6, 30), (t, 30)], ease=True)), shown((40, 28, z), t, 1.4, 3.9), when=RUN)
    arms = [group([box(a - 2, 40, 40, a + 2, 43, 52, "lamp_amber"), box(a - 6, 37, 36, a + 6, 40, 56, "graphite")],
                  slide((1, 0, 0), curve(t, [(0, 0), (2.7, 0), (3.4, 9), (t, 0)], ease=True)), when=RUN) for a in (12, 62)]
    return rig((5, 9, 6), group(solids), ram, flat, made, arms, puffs((x + 10, 28, 28), 6, 2, 4, 1.4, "puff", (2, 0)), lamp(x + 10, 138, 40))


def weld_station():
    """One station of the welding line: a lift brings a floor pan up, two robots weld the sides and roof on,
    and the finished frame sinks away. Both ends are open, so stations stand end to end. 5 x 6 x 8."""
    x, z, y, t = 40, 64, 15, 8.0
    solids = [box(0, 0, 0, 80, 3, 128, "graphite"), *track(0, 80, y - 3, z), *[box(a, 3, 4, a + 2, 34, 6, "lamp_amber") for a in (0, 39, 78)],
              box(0, 32, 4, 80, 34, 6, "lamp_amber"), box(0, 17, 4.6, 80, 18.4, 5.4, "lamp_amber"), *[box(a, 3, s, a + 4, 88, s + 4, "white") for a in (0, 76) for s in (20, 104)],
              *[box(a, 84, 20, a + 4, 92, 108, "white") for a in (0, 76)], *[box(0, 88, s, 80, 94, s + 4, "gray") for s in (30, 94)], *[box(6, 84, s, 74, 86, s + 5, "light", glow=True) for s in (46, 78)],
              box(0, 80, 98, 80, 82, 106, "gray"), *[drum("x", (0, 83, s), 1, (0, 80), c, sides=8) for s, c in ((100, "copper"), (103, "graphite"))],
              *[box(a, 3, 116, a + 22, 30, 126, "gray") for a in (6, 52)], *[box(a + 2, 12, 115.4, a + 20, 24, 116.1, "vent") for a in (6, 52)]]
    whole = body(x, y, z, "steel")
    pan, roof = whole[:3], whole[-1:]
    lift = slide((0, 1, 0), curve(t, [(0, -44), (.9, 0), (6.6, 0), (7.6, -44), (t, -44)], ease=True))
    side = lambda s: [b for b in whole[3:-1] if (b["box"][2] < z) == (s < 0)]
    moving = [group([box(x - 26, 4, z - 8, x + 26, y, z + 8, "graphite"), *pan], lift)]
    for s in (-1, 1):
        moving.append(group(side(s), shown((x, y, z), t, 1.0, 7.7), slide((0, 0, 1), curve(t, [(0, 16 * s), (1, 16 * s), (1.7, 0), (t, 0)], ease=True)), lift))
    moving.append(group(roof, shown((x, y, z), t, 2.8, 7.7), slide((0, 1, 0), curve(t, [(0, 34), (2.8, 34), (3.6, 0), (t, 0)], ease=True)), lift))
    gun = lambda a, h, s: [box(a - 1.4, h - 9, s - 1.4, a + 1.4, h - 2, s + 1.4, "graphite"), box(a - .8, h - 13, s - .8, a + .8, h - 9, s + .8, "copper")]
    for f, base in ((1, 26), (-1, 100)):
        poses = [(0, 26, 34), (1.6, 27, 30), (2.0, 24, 24), (2.7, 24, 24), (3.6, 25, 34), (4.0, 27, 28), (5.6, 27, 28), (6.2, 26, 34), (t, 26, 34)]
        moving += robot(x + 8 * f, base, f, poses, t, gun)
        spot = (x + 8 * f, 35, z - 14 * f)
        moving += [group([box(spot[0] - 2, 34, spot[2] - 2, spot[0] + 2, 38, spot[2] + 2, "light", glow=True)], shown(spot, t, a, b), when=RUN) for a, b in ((2.0, 2.7), (4.0, 5.5))]
        moving += puffs(spot, 9, 3, 1.5, 1.1, "spark", (5, 0))
    return rig((5, 6, 8), group(solids), moving)


def booth(size, solids, z0, z1, top, tex="white"):
    """Roof, back wall, sill and glazed front frame shared by the spray cell and the oven cell; both ends stay open."""
    w = size[0] * 16
    solids += [box(0, 0, 0, w, 3, size[2] * 16, "graphite"), box(0, 3, z1 - 3, w, top, z1, tex), box(0, top, z0, w, top + 6, z1, tex), box(0, 3, z0, w, 11, z0 + 3, tex),
               box(0, top - 4, z0 - .5, w, top - 2, z0 + .4, "cyan", glow=True)]
    solids += [box(x, 11, z0, x + 2, top, z0 + 3, "steel") for x in (0, w / 2 - 1, w - 2)]


def spray_cell():
    """A lit cell where two robots lay paint: the body comes up bare and goes down white. 7 x 7 x 7."""
    x, z, y, t = 56, 60, 17, 8.0
    solids = []
    booth((7, 7, 7), solids, 18, 98, 78)
    solids += [*track(0, 112, y - 3, z), *[box(4, h, 94.4, 108, h + 2, 95.2, "light", glow=True) for h in (24, 44, 64)], *[box(a, 76, 36, a + 36, 78, 84, "light", glow=True) for a in (10, 66)],
               drum("y", (30, 0, 58), 12, (84, 98), "steel_rivet", sides=18), drum("x", (0, 98, 58), 9, (0, 112), "steel_rivet", sides=16), box(62, 84, 40, 92, 108, 78, "gray"), box(66, 90, 39.4, 88, 104, 40.2, "vent_white")]
    for n, c in enumerate(("white", "red", "green", "lamp_amber")):
        solids += [drum("y", (18 + 24 * n, 0, 105), 6.4, (3, 24), c, "graphite", sides=14), drum("y", (18 + 24 * n, 0, 105), 1, (24, 70), "copper", sides=8)]
    solids.append(drum("x", (0, 70, 105), 1.4, (0, 112), "copper", sides=8))
    up = raised(7, t)
    skid = [box(x - 28, y - 3, z + s, x + 28, y, z + s + 2, "graphite") for s in (-9, 7)]
    moving = [group(skid, up), group(body(x, y, z, "steel"), shown((x, y + 10, z), t, 0, 3.4), up), group(body(x, y, z, "white", "red"), shown((x, y + 10, z), t, 3.4, t), up)]
    bell = lambda a, h, s: [drum("y", (a, 0, s), 1.6, (h - 8, h - 2), "steel", sides=10), drum("y", (a, 0, s), 2.6, (h - 11, h - 8), "bright", sides=12)]
    for f, base in ((1, 28), (-1, 90)):
        poses = [(0, 20, 36), (1.2, 14, 32), (2.4, 24, 34), (3.6, 14, 30), (4.8, 24, 36), (6.2, 16, 32), (t, 20, 36)]
        moving += robot(x + 8 * f, base, f, poses, t, bell, "white", 22)
        moving += puffs((x + 8 * f, 46, base + 20 * f), -10, 5, 1.6, 3, "puff", (3, 0))
    return rig((7, 7, 7), group(solids), moving, lamp(77, 108, 60))


def oven_cell():
    """One length of an insulated tunnel: glowing heaters, a burner on the roof and its stack. 8 x 5 x 6."""
    x, z, y, t = 64, 48, 17, 16.0
    solids = []
    booth((8, 5, 6), solids, 10, 86, 58)
    solids += [*track(0, 128, y - 3, z), box(2, 64, 14, 126, 67, 82, "graphite"), box(46, 67, 30, 82, 74, 66, "gray"), box(50, 68, 29.4, 78, 73, 30.2, "vent_white"),
               drum("y", (100, 0, 48), 6, (67, 79), "steel", "soot", sides=14), *[box(a, 42, 10, a + 26, 54, 12, "white") for a in (4, 34, 68, 98)], box(20, 3, 86, 108, 30, 94, "gray"), box(30, 10, 93.4, 60, 24, 94.2, "vent")]
    spots = [(a, h) for a in (4, 34, 68, 98) for h in (20, 32, 44)]
    heat = group([box(a, h, 82, a + 26, h + 4, 83.2, "hot", glow=True) for a, h in spots], when=RUN)
    cold = group([box(a, h, 82, a + 26, h + 4, 83.2, "dull") for a, h in spots], when=["idle", "fault"])
    work = group([*body(x, y, z, "white", "red"), *[box(x - 28, y - 3, z + s, x + 28, y, z + s + 2, "graphite") for s in (-9, 7)]], raised(14.4, t))
    fan = group([box(54, 74.4, 47, 74, 75.2, 49, "graphite"), box(63, 74.4, 38, 65, 75.2, 58, "graphite")], spin("y", (64, 75, 48), 1.2), when=RUN)
    return rig((8, 5, 6), group(solids), work, heat, cold, fan, puffs((100, 78, 48), 3, 3, 4, 4, "puff", (6, 0)), lamp(8, 64, 20))


RIGS = {"car_press": press_stand, "car_welder": weld_station, "car_sprayer": spray_cell, "car_oven": oven_cell}
BLOCKS = {"car_press_t4": "car_press", "car_welder_t4": "car_welder", "car_sprayer_t4": "car_sprayer", "car_oven_t4": "car_oven"}
CELLS = "shape"
