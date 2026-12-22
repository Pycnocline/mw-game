"""Full-size metal and ore machines of the information age: grinding mill, vertical lathe, wire line and
tube mill. One block is about a metre."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, sparks, spin, swell
from pack_rigs_chip import cabinet
from pack_rigs_works import rail

RUN = ["run"]
AT_WORK = ["run", "idle"]


def desk(x):
    """The operator's desk on the home cell, whose west edge is at `x`."""
    return [box(x, 1, 1, x + 16, 14, 11, "white"), box(x - 1, 14, 0, x + 17, 15.4, 12, "graphite"), box(x + 1, 15.4, 8, x + 15, 26, 9.6, "graphite"), box(x + 1.8, 16.2, 7.6, x + 14.2, 25.2, 8.1, "screen", glow=True), box(x + 2, 15.4, 1.6, x + 14, 16, 5.6, "gray")]


def grinding_mill():
    """A drum taller than a house front tumbles ore; a ring gear as high as the shell drives it. 14 x 10 x 9."""
    turn, y, z = 8.0, 84, 76
    at, small = (0, y, z), (0, 40, 128)
    ring = lambda r, a, b, tex, cap=None: drum("x", at, r, (a, b), tex, cap, sides=32)
    studs = [box(x, y + 51, z - 2, x + 4, y + 54, z + 2, "bright", turn=("x", 18 * k + 9 * (x // 16 % 2), at)) for x in (64, 80, 96, 112, 128) for k in range(20)]
    ribs = [box(56, y + 51.2, z - 1.4, 136, y + 53.4, z + 1.4, "graphite", turn=("x", 36 * k, at)) for k in range(10)]
    shell = group([ring(52, 56, 148, "steel_rivet"), *[ring(53.6, a, a + 3, "steel") for a in (56, 100, 145)], ring(45, 50, 56, "green_rivet"), ring(33, 45, 50, "green_rivet"), ring(45, 148, 154, "green_rivet"), ring(33, 154, 159, "green_rivet"),
                   ring(15, 24, 45, "bright"), ring(15, 159, 182, "bright"), *studs, *ribs, *gear("x", at, 58, (134, 143), "brass", 60, 2.4)], spin("x", at, turn))
    screen = group([drum("x", at, 13, (182, 212), "vent", "graphite", hollow=11, sides=16), *[drum("x", at, 14, (a, a + 2), "steel", hollow=11, sides=16) for a in (184, 196, 210)]], spin("x", at, turn))
    pinion = group([*gear("x", small, 7, (133, 144), "steel", 10, 2.4), drum("x", small, 3, (122, 164), "bright", sides=12), drum("x", small, 7, (150, 156), "red", sides=14)], spin("x", small, -turn / 7))
    still = [
        box(0, 0, 0, 224, 1, 144, "gray"), box(0, 1, 27, 224, 1.3, 29, "hazard"),
        *[box(a, 1, 50, a + 16, y - 8, 102, "stone") for a in (27, 163)], *[box(a - 1, y - 8, 54, a + 17, y, 98, "green_rivet") for a in (27, 163)], *[drum("x", at, 21, (a + 1, a + 15), "green", "green_rivet", sides=20) for a in (27, 163)],
        *[box(a + 4, y + 20, 72, a + 12, y + 25, 80, "brass") for a in (27, 163)],
        # drive behind the shell
        box(116, 1, 114, 224, 20, 142, "stone"), box(164, 20, 114, 218, 24, 142, "steel"), drum("x", small, 15, (168, 214), "vent", "green", sides=20), *[drum("x", small, 16, (a, a + 4), "green", sides=20) for a in (167, 211)], box(180, 54, 118, 202, 62, 138, "green"),
        *[box(a, 20, 119, a + 7, 48, 137, "green_rivet") for a in (123, 145)],
        # feed tower: belt gallery, chute into the trunnion
        *[box(a, 1, b, a + 4, 132, b + 4, "gray") for a in (0, 19) for b in (56, 92)], box(0, 132, 54, 24, 136, 98, "vent"), box(2, 138, 66, 24, 142, 86, "graphite", up="belt"), *[box(2, 138, b, 24, 146, b + 2, "steel_rivet") for b in (64, 86)],
        box(0, 153, 58, 27, 159, 94, "green_rivet"), *[box(a, 136, b, a + 2, 153, b + 2, "gray") for a in (1, 22) for b in (58, 92)],
        box(12, 96, 64, 26, 132, 88, "steel_rivet"), box(10, y - 10, 66, 24, 96, 86, "steel_rivet"), *[box(0, h, 57, 23, h + 3, 59, "gray") for h in (40, 88)],
        # discharge under the screen
        box(182, 24, 60, 214, 50, 92, "steel_rivet"), box(184, 50, 58, 216, 53, 94, "steel"), box(186, 14, 34, 206, 18, 70, "bright", turn=("x", -14, (0, 16, 70))), *[box(a, 1, 62, a + 4, 24, 90, "gray") for a in (184, 208)],
        # walkway in front, stairs on the west side
        box(36, 29.6, 3, 176, 32, 22, "vent"), *[box(36, 26, b, 176, 29.6, b + 2, "gray") for b in (3, 20)], *[box(a, 1, b, a + 3, 26, b + 3, "gray") for a in (37, 82, 142, 172) for b in (3, 19)],
        *[box(4 + 8 * n, 8 * n + 5, 4, 13 + 8 * n, 8 * n + 8, 21, "vent") for n in range(4)], *rail(36, 176, 3.6, 32), *cabinet(198, 1, 4, 222, 60, 24), box(201, 38, 3.4, 219, 50, 4.1, "screen", glow=True), *desk(112),
    ]
    rocks = []
    for n in range(6):
        s, b, c = 2.2 + n % 3 * .5, 70 + n * 5 % 14, 3.0
        go = lambda keys: curve(c, keys, phase=c * n / 6)
        rocks.append(group([box(3 - s + 3, 142, b - s, 6 + s, 142 + 2 * s, b + s, "ore")], slide((1, 0, 0), go([(0, 0), (2, 12), (c, 13)])), slide((0, -1, 0), go([(0, 0), (2, 0), (c, 26)])),
                           swell((6, 142, b), go([(0, .4), (.3, 1), (2.8, 1), (c, .1)])), when=RUN))
    pour = [group([box(188 + 4 * n, 68, 74, 190.4 + 4 * n, 70.4, 76.4, "ore")], slide((0, -1, 0), curve(1, [(0, 0), (1, 18)], phase=n * .37 % 1)), when=RUN) for n in range(6)]
    slurry = [group([box(188 + 3 * n, 19, 66, 191 + 3 * n, 20.4, 69, "stone")], slide((0, -.25, -1), curve(1.4, [(0, 0), (1.4, 30)], phase=n * .53 % 1.4)), when=RUN) for n in range(5)]
    return rig((14, 10, 9), group(still), shell, screen, pinion, rocks, pour, slurry, puffs((205, 98, 76), 26, 4, 5, 4, "puff", (2, 2)), lamp(210, 60, 14))


def vertical_lathe():
    """A turning table wide enough to park on, with two rams cutting a steel ring. 9 x 10 x 8."""
    turn, beat, at = 6.0, 16.0, (72, 0, 60)
    ring = lambda r, a, b, tex, cap=None, hollow=0: drum("y", at, r, (a, b), tex, cap, hollow=hollow, sides=32)
    still = [
        box(0, 0, 0, 144, 1, 128, "gray"), ring(47, 1, 13, "green_rivet"), ring(44.4, 13, 14.4, "graphite"),
        *[box(a, 1, 74, a + 26, 140, 110, "white") for a in (2, 116)], *[box(a + 3, 6, 73, a + 9, 136, 74.4, "bright") for a in (2, 14, 119, 130)], box(0, 140, 70, 144, 156, 114, "white"), box(0, 146, 69.4, 144, 149, 70.2, "cyan", glow=True), box(28, 100, 100, 116, 140, 110, "gray"),
        *[drum("y", (a, 0, 92), 8, (156, 160), "graphite", sides=16) for a in (15, 129)], box(28, 1, 112, 116, 60, 126, "gray"), *[box(a, 14, 111.4, a + 16, 40, 112.1, "vent") for a in (34, 62, 92)],
        # cross rail
        box(2, 92, 60, 142, 112, 74, "green_rivet"), *[box(2, h, 58, 142, h + 4, 60, "bright") for h in (93, 107)], drum("x", (0, 102, 58.6), 1.6, (4, 140), "thread", sides=8),
        # ladder, chip bin and desk
        box(140, 1, 82, 141.6, 140, 84, "brass"), box(140, 1, 96, 141.6, 140, 98, "brass"), *[box(140.4, 8 * k + 6, 84, 141.6, 8 * k + 7.4, 96, "brass") for k in range(16)],
        box(118, 1, 30, 142, 3, 62, "steel_rivet"), box(118, 3, 30, 142, 16, 32, "steel_rivet"), box(118, 3, 60, 142, 16, 62, "steel_rivet"), box(118, 3, 32, 120, 16, 60, "steel_rivet"), box(140, 3, 32, 142, 16, 60, "steel_rivet"), box(120, 3, 32, 140, 12, 60, "coil"),
        *cabinet(2, 1, 24, 22, 66, 56), box(5, 40, 23.4, 19, 54, 24.1, "screen", glow=True), *desk(64), *rail(2, 58, 6, 1), *rail(86, 142, 6, 1),
    ]
    table = group([ring(46, 14.4, 22, "steel", "gray"), *[box(72 - 1.4, 22, 60 + 12, 72 + 1.4, 22.5, 60 + 45, "graphite", turn=("y", 45 * k, at)) for k in range(8)], *[box(72 - 4, 22, 60 + 35, 72 + 4, 31, 60 + 43, "red", turn=("y", 90 * k + 22.5, at)) for k in range(4)]], spin("y", at, turn))
    work = group([ring(33, 22, 58, "steel_rivet", "bright", 23), ring(34.4, 24, 32, "steel", "bright", 30), *[box(72 - 1, 34, 60 + 32, 72 + 1, 56, 60 + 33.6, "copper", turn=("y", 60 * k, at)) for k in range(6)]], spin("y", at, turn), when=AT_WORK)

    def head(x, down, across, tip):
        """One ram on the rail; `tip` is where its tool ends."""
        move = [slide((0, 1, 0), down)] if down else []
        go = [slide((1, 0, 0), across)] if across else []
        saddle = group([box(x - 11, 88, 50, x + 11, 116, 58, "white"), box(x - 11, 101, 49.6, x + 11, 103, 50.1, "cyan", glow=True), box(x - 6, 116, 50, x + 6, 124, 60, "graphite")], *go)
        ram = group([box(x - 5, tip + 10, 40, x + 5, 134, 50, "bright"), box(x - 3, tip + 3, 42, x + 3, tip + 10, 48, "graphite"), box(x - 1.2, tip, 43.8, x + 1.2, tip + 3, 46.2, "brass")], *move, *go)
        chips = [group([box(x - 1, tip - 1, 42, x + 1, tip + 1, 44, "hot" if k % 2 else "spark", glow=True)], swell((x, tip, 43), curve(.8, [(0, 1), (.6, .7), (.8, 0)], phase=.16 * k)), slide((.5 * (k - 2), 0, -1), curve(.8, [(0, 0), (.8, 9)], phase=.16 * k)),
                        slide((0, 1, 0), curve(.8, [(0, 0), (.2, 3), (.8, -12)], phase=.16 * k)), *move, *go, when=RUN) for k in range(5)]
        return [saddle, ram, *chips]

    outer = head(40, curve(beat, [(0, 0), (12, -22), (12.6, -22), (15, 0), (beat, 0)], ease=False), None, 54)
    inner = head(90, None, curve(beat, [(0, 0), (12, 7), (14, 7), (beat, 0)]), 58.4)
    return rig((9, 10, 8), group(still), table, work, outer, inner, lamp(72, 156, 76))


def guards(length, gaps):
    """Floor plate, yellow line, handrails and back cabinets of a line `length` long; no rail across `gaps`."""
    out = [box(0, 0, 0, length, 1, 96, "gray"), box(0, 1, 15, length, 1.3, 17, "hazard")]
    for a, b in gaps:
        out += rail(a, b, 14, 1)
    return out


def wire_line():
    """Rod runs from a coil through six blocks and an annealer onto a spool. 16 x 5 x 6."""
    front, high = 30, 36  # the wire keeps to this line, z and y
    blocks = [(64 + 24 * k, 2.4 - .32 * k) for k in range(5)]
    solids = guards(256, ((4, 120), (152, 252))) + [
        *cabinet(48, 1, 70, 176, 60, 94), *[box(a, 34, 69.4, a + 14, 46, 70.1, "screen", glow=True) for a in (56, 88, 120, 152)], box(48, 1, 22, 176, 22, 66, "white"), box(48, 12, 21.4, 176, 14, 22.1, "cyan", glow=True), box(48, 22, 22, 176, 24, 66, "graphite"),
        *[box(a - 14, 24, front - 5, a - 10, 34, front + 5, "green") for a, _ in blocks], *[box(a - 15, 32, front - 4, a - 9, 40, front + 4, "brass") for a, _ in blocks],
        # annealer: a glowing tube between two housings
        *[box(a, 1, 20, a + 6, 52, 44, "white") for a in (180, 206)], box(186, 1, 22, 206, 22, 42, "gray"), box(180, 52, 18, 212, 56, 46, "graphite"), drum("x", (0, high, front), 5, (186, 206), "ceramic", hollow=3.6, sides=16),
        # coil stand and spooler
        drum("y", (24, 0, 50), 10, (1, 12), "graphite", sides=20), drum("y", (234, 0, 50), 12, (1, 16), "graphite", sides=20), box(218, 1, 74, 250, 62, 92, "white"), box(222, 36, 73.4, 246, 52, 74.1, "screen", glow=True), box(218, 1, 20, 222, 44, 24, "gray"),
        # gantry with lights
        *[box(a, 1, 66, a + 4, 76, 70, "white") for a in (40, 178)], box(36, 72, 30, 224, 76, 34, "gray"), box(36, 72, 66, 224, 76, 70, "gray"), *[box(a, 74, 30, a + 4, 79, 70, "gray") for a in (40, 110, 178)], *[box(a, 69, 40, a + 60, 71, 45, "light", glow=True) for a in (46, 114)], box(52, 70, 48, 172, 80, 62, "steel_rivet"), *desk(128),
    ]
    moving = []
    for k, (x, turn) in enumerate(blocks):
        at = (x, 0, 41)
        moving.append(group([drum("y", at, 11.6, (24, 26), "graphite", sides=24), drum("y", at, 10.6, (26, 50), "steel", sides=24), drum("y", at, 11.2, (31, 42), "coil_across", "copper", sides=24), drum("y", at, 11.6, (50, 52), "gray", sides=24),
                             *[box(x - 1, 52, 41, x + 1, 53, 52, "cyan", turn=("y", 120 * n, at)) for n in range(3)], drum("y", at, 3, (52, 56), "bright", sides=12)], spin("y", at, turn)))
    coil, spool = (24, 0, 50), (234, 0, 50)
    moving.append(group([drum("y", coil, 21, (12, 14), "steel", sides=24), drum("y", coil, 20, (14, 44), "coil_across", "copper", hollow=13, sides=24), *[box(35, 14, 48.6, 37.4, 56, 51.4, "lamp_amber", turn=("y", 60 * n, coil)) for n in range(6)]], spin("y", coil, 5)))
    moving.append(group([drum("y", spool, 21, (16, 18), "graphite", sides=24), drum("y", spool, 19.4, (18, 46), "coil_across", "bright", sides=24), drum("y", spool, 21, (46, 48), "graphite", sides=24), *[box(233, 48, 50, 235, 49, 69, "cyan", turn=("y", 120 * n, spool)) for n in range(3)]], spin("y", spool, 1.4)))
    knots = [24, *[x - 12 for x, _ in blocks], 180, 234]
    wire = [drum("x", (0, high, front), 1.5 - .16 * k, (a, b), "copper" if k < 6 else "bright", sides=8) for k, (a, b) in enumerate(zip(knots, knots[1:]))]
    heat = group([drum("x", (0, high, front), 2.6, (186, 206), "fire", sides=10, glow=True)], swell((196, high, front), curve(2, [(0, .96), (1, 1), (2, .96)])), when=RUN)
    spread = group([box(217, 34, 24, 223, 39, 32, "red")], slide((0, 1, 0), curve(6, [(0, -8), (3, 5), (6, -8)])))
    return rig((16, 5, 6), group(solids), moving, group(wire, when=AT_WORK), heat, spread, puffs((196, 56, 32), 20, 4, 4, 2.4, "puff", (2, 1)), lamp(110, 76, 32))


def tube_mill():
    """A steel strip is rolled round, welded shut and sawn into tubes. 18 x 5 x 6."""
    line, mid, beat, stands = 32, 42, 5.0, (70, 90, 110, 130)
    axis = (0, line, mid)
    solids = guards(288, ((4, 136), (168, 284))) + [
        # uncoiler
        box(8, 1, 60, 40, 20, 80, "green"), box(14, 20, 60, 34, 66, 76, "green_rivet"), box(44, 1, 26, 52, 28, 58, "gray"),
        # mill bed and its drives
        box(56, 1, 24, 214, 18, 60, "white"), box(56, 10, 23.4, 214, 12, 24.1, "cyan", glow=True), *cabinet(56, 1, 76, 136, 58, 94), *[box(a, 34, 75.4, a + 14, 46, 76.1, "screen", glow=True) for a in (62, 94, 118)],
        *[drum("z", (a, line - 9, 0), 5, (62, 74), "vent", "green", sides=14) for a in stands], *[box(a - 6, 1, 62, a + 6, 18, 75, "gray") for a in stands],
        # welder
        *cabinet(142, 1, 64, 176, 72, 94), box(146, 46, 63.4, 172, 60, 64.1, "screen", glow=True), box(150, 56, 38, 162, 66, 64, "gray"), drum("y", (156, 0, mid), 3, (44, 56), "copper", sides=12), *[drum("x", axis, 9, (a, a + 2), "copper", hollow=7, sides=16) for a in (146, 150)],
        # cooling trough
        box(172, 18, 28, 208, 22, 56, "steel"), box(172, 22, 28, 208, 30, 30, "steel"), box(172, 22, 54, 208, 30, 56, "steel"), drum("x", (0, 48, mid), 2, (172, 208), "bright", sides=10), *[box(a, 30, 54, a + 2, 48, 56, "gray") for a in (173, 205)], *[box(a, 47, mid, a + 2, 49, 55, "gray") for a in (173, 205)],
        # saw rails and the rack of finished tubes
        box(214, 1, 26, 250, 14, 58, "gray"), *[box(214, 14, b, 250, 16, b + 3, "bright") for b in (28, 53)], *[box(a, 1, 24, a + 4, 24, 92, "green_rivet") for a in (252, 280)], *[box(a, 24, 88, a + 4, 48, 92, "green_rivet") for a in (252, 280)],
        *[drum("x", (0, 29 + 9 * h, 62 + 9.6 * n + 4.8 * h), 4.6, (246, 287), "steel", "graphite", hollow=3.6, sides=14) for h in range(2) for n in range(3 - h)], *cabinet(196, 1, 76, 240, 50, 94),
        # gantry with lights
        *[box(a, 1, 70, a + 4, 76, 74, "white") for a in (48, 184, 244)], box(44, 72, 30, 252, 76, 34, "gray"), box(44, 72, 70, 252, 76, 74, "gray"), *[box(a, 74, 30, a + 4, 79, 74, "gray") for a in (48, 184, 244)], *[box(a, 69, 38, a + 60, 71, 43, "light", glow=True) for a in (56, 122, 186)], box(60, 68, 52, 240, 80, 66, "steel_rivet"), *desk(144),
    ]
    moving = [group([drum("z", (24, line + 20, 0), 21, (30, 54), "bright", "steel", hollow=8, sides=28), drum("z", (24, line + 20, 0), 8, (27, 62), "graphite", sides=16), *[box(23, line + 20, 28.6, 25, line + 40, 30.2, "lamp_amber", turn=("z", 120 * k, (24, line + 20, 0))) for k in range(3)]], spin("z", (24, line + 20, 0), 12))]
    for n, x in enumerate(stands):
        for z in (27, 53):
            solids += [box(x - 7, 18, z, x - 3.4, 52, z + 5, "green_rivet"), box(x + 3.4, 18, z, x + 7, 52, z + 5, "green_rivet"), box(x - 7, 52, z, x + 7, 57, z + 5, "green"), drum("y", (x, 0, z + 2.5), 2, (57, 61), "bright", sides=10)]
        for side, tex in ((-1, "steel"), (1, "bright")):
            at = (x, line + side * 9, 0)
            moving.append(group([drum("z", at, 7.4, (33, 51), tex, "brass", sides=18), drum("z", at, 2.6, (28, 62), "steel", sides=10), box(x - .8, at[1] + 6.8, 34, x + .8, at[1] + 7.8, 50, "graphite")], spin("z", at, side * 2.4)))
    strip = [box(24, line - 1, mid - 11, 70, line, mid + 11, "steel")]
    for n, (a, b) in enumerate(zip(stands, stands[1:])):
        half, tall = 9.6 - 1.6 * n, 3 + 2.6 * n
        strip += [box(a, line - 4.6, mid - half, b, line - 3.6, mid + half, "steel"), *[box(a, line - 4.6, c, b, line - 4.6 + tall, c + 1, "steel") for c in (mid - half, mid + half - 1)]]
    strip += [drum("x", axis, 5, (130, 156), "steel", hollow=3.8, sides=18), drum("x", axis, 5, (156, 232), "steel", "graphite", hollow=3.8, sides=18)]
    seam = group([box(156, line + 4.6, mid - .7, 172, line + 5.4, mid + .7, "hot", glow=True)], when=RUN)
    arc = group([drum("y", (156, 0, mid), 1.8, (37.4, 44), "cyan", sides=8, glow=True)], swell((156, 38, mid), curve(.3, [(0, .7), (.1, 1.2), (.2, .8), (.3, .7)])), when=RUN)
    ride = slide((1, 0, 0), curve(beat, [(0, 0), (1.6, 14), (2.4, 14), (4, 0), (beat, 0)], ease=True))
    saw = group([box(216, 16, 26, 230, 20, 58, "red"), box(217, 20, 55, 229, 62, 60, "red"), box(218, 54, 44, 228, 62, 56, "graphite")], ride)
    disc = [drum("x", (0, 52, mid), 11, (222, 223.4), "bright", "steel", sides=24)]
    blade = group(disc, spin("x", (0, 52, mid), .5), slide((0, -1, 0), curve(beat, [(0, 0), (.5, 0), (1.2, 12), (1.6, 0), (beat, 0)])), ride, when=RUN)
    parked = group(disc, when=["idle", "fault"])
    tube = group([drum("x", axis, 5, (244, 284), "bright", "graphite", hollow=3.8, sides=18)], slide((1, 0, 0), curve(beat, [(0, -8), (1.6, -6), (3, 0), (beat, 0)])), slide((0, 0, 1), curve(beat, [(0, 0), (3, 0), (4.4, 22), (beat, 22)], ease=True)),
                 shown((264, line, mid), beat, 1.3, 4.8), when=RUN)
    mist = [p for a in (180, 192, 204) for p in puffs((a, 40, mid), 18, 3, 2.4, 2.4, "puff", (3, 1))]
    return rig((18, 5, 6), group(solids), moving, group(strip, when=AT_WORK), seam, arc, saw, blade, parked, tube, mist, sparks((156, 38, mid - 2), .8, .05, 14, count=10, up=8), lamp(120, 76, 32))


RIGS = {"grinding_mill": grinding_mill, "vertical_lathe": vertical_lathe, "wire_line": wire_line, "tube_mill": tube_mill}
BLOCKS = {"crusher_t5": "grinding_mill", "lathe_t5": "vertical_lathe", "wire_drawer_t5": "wire_line", "former_t5": "tube_mill"}
CELLS = "spun"
