"""Work stations of the shipyard: plate cutting, block welding, block painting, propeller and rudder shops, a length of
dry dock under its gantry crane and a length of fitting-out quay. One block is about a metre; the hull runs east-west,
so stations of a kind placed end to end read as one ship on one slip."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin
from pack_rigs_car import robot
from pack_rigs_car_final import motor
from pack_rigs_chip import RUN

STILL = ["idle", "fault"]


def shell(x0, x1, y, z, wide, tall, low, high, ribs=True):
    """A length of open hull from `x0` to `x1`: flat bottom on `y`, a stepped bilge, flared sides, frames inside.
    `low` paints it below the waterline and `high` above."""
    h = wide / 2
    line = y + tall * .45
    out = [box(x0, y, z - h * .6, x1, y + 2, z + h * .6, low)]
    for f in (-1, 1):
        side = lambda a, b, lo, hi, tex: box(x0, lo, min(z + f * a, z + f * b), x1, hi, max(z + f * a, z + f * b), tex)
        out += [side(h * .58, h * .82, y + 2, y + 4, low), side(h * .8, h * .93, y + 4, y + 9, low), side(h * .91, h, y + 9, line, low),
                side(h * .91, h, line, y + tall, high), side(h * .86, h + 1.4, y + tall, y + tall + 1.6, "graphite")]
        if ribs:
            for x in range(int(x0) + 6, int(x1) - 2, 14):
                out.append(box(x, y + 4, min(z + f * h * .78, z + f * h * .91), x + 2, y + tall, max(z + f * h * .78, z + f * h * .91), "steel_rivet"))
    if ribs:
        out += [box(x, y + 2, z - h * .7, x + 2, y + 6, z + h * .7, "steel_rivet") for x in range(int(x0) + 6, int(x1) - 2, 14)]
    return out


def cutter():
    """A torch gantry walks along a slatted table and cuts hull plates out of a steel sheet. 8 x 5 x 7."""
    t, y, z = 10.0, 16, 58
    solids = [box(0, 0, 0, 128, 3, 112, "graphite"), *[box(0, 3, s, 128, y - 3, s + 4, "gray") for s in (18, 92)], *[box(x, 3, 22, x + 2, y, 94, "steel") for x in range(3, 126, 9)],
              *[box(0, y + 1, s, 128, y + 4, s + 3, "bright") for s in (11, 98)], *[box(0, 3, s, 128, y + 1, s + 5, "gray") for s in (10, 97)], box(0, 3, 2, 128, 3.3, 5, "hazard"),
              *[box(x, 3, 104, x + 8, 66, 112, "white") for x in (0, 120)], box(0, 66, 102, 128, 76, 112, "white"), drum("x", (0, 63, 108), 1.6, (8, 120), "copper", sides=8)]
    sheet = [box(1, y, 24, 127, y + 1.6, 92, "steel")]
    marks = [box(a, y + 1.6, s, b, y + 1.9, s + .8, "graphite") for s in (40, 58, 76) for a, b in ((6, 122),)] + [box(x, y + 1.6, 28, x + .8, y + 1.9, 88, "graphite") for x in (36, 66, 96)]
    walk = slide((1, 0, 0), curve(t, [(0, 0), (.8, 0), (7.4, 88), (8.2, 88), (t, 0)], ease=True))
    bridge = [box(12, y + 4, 9, 26, 40, 16, "lamp_amber"), box(12, y + 4, 95, 26, 40, 101.6, "lamp_amber"), box(12, 40, 9, 26, 48, 101.6, "lamp_amber"), box(11.4, 42, 10, 12, 46, 101, "graphite"), box(14, 48, 40, 24, 54, 60, "gray")]
    head = [s for c in (40, 58, 76) for s in (box(15, 28, c - 4, 23, 44, c + 4, "white"), drum("y", (19, 0, c), 1.6, (y + 4, 28), "copper", sides=10))]
    torch = [group([box(18.4, y + 1.4, c - .6, 19.6, y + 4, c + .6, "hot", glow=True)], shown((19, y + 2, c), t, .8, 7.4), walk, when=RUN) for c in (40, 58, 76)]
    glint = [dict(g, ops=[*g["ops"], walk]) for c in (40, 58, 76) for g in sparks((19, y + 2.4, c), 1.0, .1, 9, count=5, life=.6, up=4)]
    return rig((8, 5, 7), group(solids + sheet + marks), group(bridge + head, walk), torch, glint, lamp(4, 76, 107))


def block_welder():
    """Two robots on rails weld ribs into a hull block that rests on a cradle, under a fume duct. 8 x 7 x 9."""
    t, z, y = 9.0, 74, 14
    solids = [box(0, 0, 0, 128, 3, 144, "graphite"), box(0, 3, 2, 128, 3.3, 5, "hazard"), *[box(x, 3, z - 30, x + 8, y, z + 30, "lamp_amber") for x in (12, 60, 108)],
              *[box(x, 3, z + 34 * f - 3, x + 8, y + 12, z + 34 * f + 3, "lamp_amber") for x in (12, 108) for f in (-1, 1)],
              *[box(x, 3, 134, x + 5, 106, 140, "white") for x in (0, 123)], *[box(x, 100, 60, x + 5, 106, 140, "white") for x in (0, 123)], drum("x", (0, 102, 100), 6, (0, 128), "steel", sides=14),
              *[drum("y", (x, 0, 100), 4, (88, 97), "gray", sides=12) for x in (34, 94)], *[box(x - 8, 84, 92, x + 8, 88, 108, "gray") for x in (34, 94)], box(20, 3, 128, 56, 40, 142, "gray"), box(24, 20, 127.4, 44, 34, 128, "screen", glow=True)]
    block = shell(2, 126, y, z, 64, 46, "steel", "steel")
    seams = group([box(63.4, y + 6, z + 29.2 * f - .5, 64.6, y + 44, z + 29.2 * f + .5, "ember", glow=True) for f in (-1, 1)], when=RUN)
    gun = lambda a, h, s: [box(a - 1.4, h - 3, s - 1.4, a + 1.4, h + 5, s + 1.4, "bright"), drum("y", (a, 0, s), .8, (h - 9, h - 3), "copper", sides=8)]
    poses = [(0, 22, 18), (1.5, 26, 24), (3, 24, 12), (4.5, 27, 22), (6, 23, 8), (7.5, 26, 18), (t, 22, 18)]
    arms = robot(40, 20, 1, poses, t, gun, "lamp_amber", 34) + robot(88, 20, 1, poses, t, gun, "lamp_amber", 34)
    glint = [g for x, c in ((40, z - 31), (88, z - 31), (64, z + 20)) for g in sparks((x, y + 30, c), .8, .1, 10, count=6, life=.5, up=4)]
    return rig((8, 7, 9), group(solids + block), seams, arms, glint, puffs((34, 70, 100), 12, 4, 4, 3, "puff", (0, 0)), lamp(4, 106, 137))


def paint_house():
    """A hull block in a lit paint house; lances ride up and down both sides and the primer turns to finish coat. 9 x 8 x 9."""
    t, z, y, w = 14.0, 72, 14, 144
    solids = [box(0, 0, 0, w, 3, 144, "graphite"), *[box(x, 3, z - 28, x + 8, y, z + 28, "gray") for x in (14, 68, 122)], box(0, 3, 132, w, 112, 138, "white"), box(0, 112, 6, w, 116, 138, "white"),
              *[box(x, 3, 6, x + 5, 112, 12, "white") for x in (0, w - 5)], box(0, 98, 6, w, 112, 10, "white"), *[box(12, 106, s, w - 12, 108, s + 6, "light", glow=True) for s in (30, 70, 108)],
              *[box(x, 40, 131, x + 26, 80, 132, "vent_white") for x in (10, 44, 78, 112)], box(30, 116, 40, 114, 124, 104, "gray"), drum("y", (72, 0, 116), 6, (116, 127), "steel", "soot", sides=14), box(5, 3, 8, w - 5, 3.3, 10, "hazard")]
    raw = group(shell(6, w - 6, y, z, 64, 46, "steel", "steel"), shown((72, y + 20, z), t, 0, 6.6), when=RUN)
    done = group(shell(6, w - 6, y, z, 64, 46, "red", "white"), shown((72, y + 20, z), t, 6.6, t), when=RUN)
    rest = group(shell(6, w - 6, y, z, 64, 46, "red", "white"), when=STILL)
    ride = slide((0, 1, 0), curve(t, [(0, 0), (1.5, 44), (3, 0), (4.5, 44), (6, 0), (t, 0)], ease=True))
    moving = []
    for x in (36, 108):
        for c, f in ((22, 1), (124, -1)):
            solids += [box(x - 3, 3, c - 3, x + 3, 98, c + 3, "gray"), box(x - 1, 6, c + f * 3 - .4, x + 1, 96, c + f * 3 + .4, "bright")]
            lo, hi = sorted((c + f * 3, c + f * 13))
            moving.append(group([box(x - 5, 18, c - 5, x + 5, 28, c + 5, "lamp_amber"), box(x - 1.2, 22, lo, x + 1.2, 24.4, hi, "bright")], ride))
            for n in range(4):
                a = f * (15 + 2.4 * n)
                moving.append(group([box(x - 1 - 1.3 * n, 22 - n, c + a - 1, x + 1 + 1.3 * n, 25 + n, c + a + 1, "puff")], shown((x, 23, c + a), 1.0, .1 * n, .55 + .1 * n), shown((x, 23, c + a), t, 0, 6.4), ride, when=RUN))
    return rig((9, 8, 9), group(solids), raw, done, rest, moving, puffs((72, 127, 116), 4, 3, 4, 3, "puff", (4, 0)), lamp(10, 116, 20))


def blades(x, y, z, r, tex, count=4):
    """A ship's propeller facing north: a boss with skewed blades."""
    out = [drum("z", (x, y, 0), r * .24, (z - 5, z + 5), tex, sides=14), drum("z", (x, y, 0), r * .15, (z - 8, z - 5), tex, sides=12)]
    for n in range(count):
        a = n * 360 / count
        out += [box(x - r * .16, y + r * .18, z - 1.6, x + r * .2, y + r * .6, z + 1.6, tex, turn=("z", a, (x, y, z))), box(x - r * .12, y + r * .55, z - 1.1, x + r * .36, y + r * .95, z + 1.1, tex, turn=("z", a, (x, y, z)))]
    return out


def screw_mill():
    """A cast propeller turns on a spindle while a polishing head sweeps its blades. 5 x 6 x 5."""
    t, x, y, z, r = 6.0, 40, 48, 34, 30
    solids = [box(0, 0, 0, 80, 3, 80, "graphite"), box(24, 3, 44, 56, 40, 76, "green_rivet"), box(20, 34, 46, 60, 62, 76, "green"), drum("z", (x, y, 0), 7, (40, 46), "bright", sides=16), box(0, 3, 14, 80, 6, 26, "gray"),
              box(0, 6, 18, 80, 8, 22, "bright"), box(64, 3, 62, 78, 34, 76, "gray"), box(66, 20, 61.4, 76, 30, 62, "screen", glow=True), *blades(12, 20, 70, 15, "copper"), box(2, 3, 62, 22, 6, 78, "lamp_amber"),
              *[box(x, 3, 70, x + 8, 82, 78, "white") for x in (0, 72)], box(0, 82, 66, 80, 92, 78, "white"), box(33, 66, 60, 47, 82, 74, "gray"), box(26, 78, 40, 54, 82, 66, "light", glow=True)]
    sweep = slide((1, 0, 0), curve(t, [(0, 0), (t / 2, 36), (t, 0)], ease=True))
    head = [box(16, 8, 12, 28, 40, 24, "lamp_amber"), box(18, 40, 14, 26, 58, 22, "gray"), drum("z", (22, 52, 0), 4, (22, 28), "graphite", sides=14)]
    turning = group(blades(x, y, z, r, "copper"), spin("z", (x, y, z), 6))
    glint = [dict(g, ops=[*g["ops"], sweep]) for g in sparks((22, 52, 29), .7, .1, 8, count=6, life=.4, up=3)]
    return rig((5, 6, 5), group(solids), turning, group(head, sweep), glint, lamp(40, 92, 72))


def rudder_bench():
    """A rudder blade on a jig; a welding carriage runs down its edge. 5 x 5 x 4."""
    t = 7.0
    solids = [box(0, 0, 0, 80, 3, 64, "graphite"), *[box(x, 3, 12, x + 6, 16, 52, "lamp_amber") for x in (8, 37, 66)], box(4, 3, 54, 30, 40, 63, "gray"), box(8, 22, 53.4, 24, 34, 54, "screen", glow=True),
              *[box(x, 3, 56, x + 4, 74, 61, "white") for x in (36, 76)], box(36, 70, 28, 80, 75, 61, "white")]
    blade = [box(8, 16, 16, 70, 20, 46, "steel"), box(12, 20, 20, 66, 22, 42, "steel_rivet"), box(70, 16.6, 24, 75, 19.4, 40, "steel"), drum("x", (0, 18, 44), 3, (4, 78), "bright", sides=12)]
    run = slide((1, 0, 0), curve(t, [(0, 0), (.6, 0), (5.6, 48), (6.2, 48), (t, 0)], ease=True))
    cart = [box(10, 26, 14, 22, 34, 24, "lamp_amber"), drum("y", (16, 0, 19), 1, (21, 26), "copper", sides=8), box(14, 34, 17, 18, 36, 21, "graphite")]
    glint = [dict(g, ops=[*g["ops"], run]) for g in sparks((16, 22, 19), .8, .1, 7, count=5, life=.45, up=3)]
    return rig((5, 5, 4), group(solids + blade), group(cart, run), glint, lamp(58, 75, 44))


def crane(solids, w, h, d, tone="lamp_amber"):
    """The legs and twin girders of a gantry that spans a station from south to north."""
    for x in (6, w - 14):
        solids += [box(x, 3, s, x + 8, h - 14, s + 8, tone) for s in (2, d - 10)]
        solids += [box(x, h - 14, 2, x + 8, h - 4, d - 2, tone), box(x + 3, h - 4, 2, x + 5, h - 2, d - 2, "bright")]
    solids += [box(0, 3, s, w, 5, s + 8, "steel_rivet") for s in (2, d - 10)]
    solids += [box(6, h - 24, s, w - 6, h - 20, s + 4, tone) for s in (4, d - 8)]


def dock_length():
    """Eight metres of dry dock: keel blocks, dock walls with stairs, a hull growing on the slip, and a gantry crane that
    lowers the next block into it. 8 x 16 x 16."""
    w, h, d = 128, 256, 256
    t, z, y = 18.0, 128, 18
    solids = [box(0, 0, 0, w, 3, d, "gray"), *[box(x, 3, z - 7, x + 12, y, z + 7, "graphite") for x in (8, 40, 72, 104)], *[box(x, 3, z + 40 * f - 5, x + 8, y + 3, z + 40 * f + 5, "lamp_amber") for x in (20, 100) for f in (-1, 1)]]
    for f, near in ((-1, 30), (1, d - 30)):
        for n in range(3):
            a, b = sorted((near, near + f * (18 - 5 * n)))
            solids.append(box(0, 3 + 14 * n, a, w, 17 + 14 * n, b, "gray"))
        a, b = sorted((near + f * 7, near + f * 8))
        solids.append(box(0, 58, a, w, 59.4, b, "lamp_amber"))
        solids += [box(x, 45, a, x + 1.4, 58, b, "lamp_amber") for x in range(4, w, 24)]
    crane(solids, w, h, d)
    base = shell(0, w, y, z, 112, 40, "red", "red")
    top = lambda: [s for f in (-1, 1) for s in (box(2, y + 41.6, z + f * 53.5 - 2.5, w - 2, y + 66, z + f * 53.5 + 2.5, "white"), box(2, y + 66, z + f * 54 - 3.4, w - 2, y + 68, z + f * 54 + 3.4, "graphite"),
                                                    *[box(x, y + 41.6, z + f * 49 - 2.5, x + 2, y + 66, z + f * 49 + 2.5, "steel_rivet") for x in range(10, w - 8, 18)])] + [box(x, y + 44, z - 51, x + 4, y + 48, z + 51, "steel_rivet") for x in (20, 62, 104)]
    fall = slide((0, 1, 0), curve(t, [(0, 104), (2, 104), (8, 0), (t, 0)], ease=True))
    block = group(top(), shown((64, y + 52, z), t, .4, 17.4), fall, when=RUN)
    hook = slide((0, 1, 0), curve(t, [(0, 104), (2, 104), (8, 0), (10, 0), (15, 104), (t, 104)], ease=True))
    lift = [box(8, y + 74, z - 3, w - 8, y + 80, z + 3, "lamp_amber"), *[box(x, y + 68, z + 50 * f - .5, x + 1, y + 75, z + 50 * f + .5, "graphite") for x in (20, 107) for f in (-1, 1)], box(54, y + 80, z - 6, 74, y + 90, z + 6, "graphite"),
            box(18, y + 74, z - 52, 22, y + 78, z + 52, "lamp_amber"), box(106, y + 74, z - 52, 110, y + 78, z + 52, "lamp_amber")]
    trolley = [box(2, h - 12, z - 18, w - 2, h - 5, z + 18, "gray"), box(44, h - 24, z - 14, 84, h - 12, z + 14, "white"), box(48, h - 21, z - 14.6, 80, h - 15, z - 14, "screen", glow=True)]
    ropes = [box(x, y + 90, z - .6, x + 1.2, h - 24, z + .6, "graphite") for x in (57, 70)]
    glint = [g for x in (30, 64, 98) for g in sparks((x, y + 42, z - 57), .9, .1, 10, count=5, life=.5, up=4)]
    return rig((8, 16, 16), group(solids + base + trolley + ropes), block, group(top(), when=STILL), group(lift, hook, when=RUN), group(lift, slide((0, 1, 0), curve(1, [(0, 70), (1, 70)])), when=STILL), glint, lamp(10, h - 18, 6))


def quay_length():
    """Eight metres of fitting-out quay: a painted hull afloat in its basin, a jib crane setting an engine through the
    open deck, pipes and cable drums on the quay. 8 x 13 x 12."""
    w, h, d = 128, 208, 192
    t, z, y = 16.0, 70, 8
    solids = [box(0, 0, 0, w, 3, d, "gray"), box(0, 3, 4, w, 14, 132, "cyan"), box(0, 3, 0, w, 24, 4, "gray"), box(0, 3, 132, w, 26, d, "gray"), box(0, 26, 132, w, 26.4, 136, "hazard"),
              *[drum("y", (x, 0, 140), 3, (26, 34), "graphite", sides=12) for x in (16, 112)], *[drum("x", (0, 46, 131), 4, (x - 5, x + 5), "graphite", sides=12) for x in (24, 64, 104)]]
    hull = shell(0, w, y, z, 104, 56, "red", "white") + [box(0, y + 42, z - 46, 34, y + 45, z + 46, "steel_rivet"), box(94, y + 42, z - 46, w, y + 45, z + 46, "steel_rivet"), box(34, y + 20, z - 40, 94, y + 23, z + 40, "steel_rivet"),
                                                          *[box(32, y + 42, z + 42 * f - 2, 96, y + 52, z + 42 * f + 2, "copper") for f in (-1, 1)], *[box(x, y + 42, z - 44, x + 4, y + 52, z + 44, "copper") for x in (30, 94)],
                                                          *[box(x, y + 57, z + f * 50 - .6, x + 1.2, y + 68, z + f * 50 + .6, "bright") for x in range(4, 92, 16) for f in (-1, 1)], *[box(0, y + 67, z + f * 50 - .5, 94, y + 68.2, z + f * 50 + .5, "bright") for f in (-1, 1)]]
    cx, cz = 64, 164
    solids += [box(cx - 14, 26, cz - 14, cx + 14, 34, cz + 14, "graphite"), box(cx - 8, 34, cz - 8, cx + 8, h - 40, cz + 8, "lamp_amber"), box(cx - 12, h - 40, cz - 12, cx + 12, h - 24, cz + 12, "white"), box(cx - 12.6, h - 36, cz - 10, cx - 12, h - 27, cz + 10, "screen", glow=True),
               box(cx - 5, h - 24, z - 14, cx + 5, h - 16, cz + 24, "lamp_amber"), box(cx - 9, h - 26, cz + 12, cx + 9, h - 12, cz + 27, "graphite"), box(cx - 8, h - 16, cz - 4, cx + 8, h - 2, cz + 8, "lamp_amber"),
               box(4, 26, 160, 34, 58, 184, "gray"), box(8, 38, 159.4, 24, 52, 160, "vent"), *[s for x in (96, 114) for s in (drum("x", (0, 40, 172), 13, (x - 6, x - 4), "lamp_amber", sides=16), drum("x", (0, 40, 172), 13, (x + 4, x + 6), "lamp_amber", sides=16), drum("x", (0, 40, 172), 9, (x - 4, x + 4), "graphite", sides=16))]]
    hang = slide((0, 1, 0), curve(t, [(0, 84), (1.5, 84), (7, 0), (t, 0)], ease=True))
    hook = slide((0, 1, 0), curve(t, [(0, 84), (1.5, 84), (7, 0), (9, 0), (13.5, 84), (t, 84)], ease=True))
    engine = motor(cx, y + 23, z)
    goods = [group(engine, shown((cx, y + 30, z), t, .3, 15.6), hang, when=RUN), group(engine, when=STILL), group([box(cx - 10, y + 40, z - 1.5, cx + 10, y + 43, z + 1.5, "lamp_amber"), box(cx - .7, y + 43, z - .7, cx + .7, y + 90, z + .7, "graphite"), *[box(cx + a, y + 33, z - .4, cx + a + .8, y + 40, z + .4, "graphite") for a in (-8, 7)]], hook)]
    glint = [g for g in sparks((44, y + 24, z - 22), 1.1, .1, 9, count=5, life=.5, up=4)]
    return rig((8, 13, 12), group(solids + hull), goods, glint, lamp(40, 26, 150))


RIGS = {"ship_cutter": cutter, "ship_welder": block_welder, "ship_sprayer": paint_house, "ship_screw": screw_mill, "ship_rudder": rudder_bench, "ship_dock": dock_length, "ship_outfit": quay_length}
BLOCKS = {f"{k}_t4": k for k in RIGS}
CELLS = "shape"
