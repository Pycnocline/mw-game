"""Stations of the aluminium works, one block to the metre: digester, precipitator, rotary calciner,
reduction cell, ingot caster, rolling stand and extrusion press.

Each one is a single workstation meant to stand in a row with its neighbours: cells share a busbar
that runs the full width, so a line of them reads as one potline."""
from pack_rig_kit import box, curve, drum, group, ladder, lamp, puffs, rig, slide, spin, swell
from pack_rigs_chip import RUN, cabinet, console

REST = ["idle", "fault"]


def legs(cx, cz, r, top):
    """Four posts under a vessel."""
    return [box(x - 3, 0, z - 3, x + 3, top, z + 3, "gray") for x in (cx - r, cx + r) for z in (cz - r, cz + r)]


def deck(y, x0, x1, z0, z1, gate=None):
    """A platform with a guard rail along the front and down both ends. `gate` is the stretch of the front left
    open for a ladder; without one the west end is open."""
    runs = [(x0, gate[0]), (gate[1], x1)] if gate else [(x0, x1)]
    out = [box(x0, y, z0, x1, y + 3, z1, "gray")]
    for h in (10, 17):
        out += [box(a, y + h, z0, b, y + h + 1.4, z0 + 1.4, "lamp_amber") for a, b in runs if b - a > 1.4]
        out += [box(x, y + h, z0, x + 1.4, y + h + 1.4, z1, "lamp_amber") for x in ([x0] if gate else []) + [x1 - 1.4]]
    posts = {a for run in runs for a in (run[0], run[1] - 1.4)} | {x for x in range(int(x0) + 44, int(x1) - 10, 22)}
    return out + [box(x, y + 3, z0, x + 1.4, y + 17, z0 + 1.4, "gray") for x in sorted(posts)]


def digester():
    """A jacketed pressure vessel on legs, stirred from the top. 7 x 10 x 7."""
    c = (56, 0, 60)
    ring = lambda r, a, b, tex, **k: drum("y", c, r, (a, b), tex, sides=24, **k)
    solids = [
        box(0, 0, 0, 112, 3, 112, "graphite"), *legs(56, 60, 30, 24),
        ring(26, 18, 24, "steel"), ring(40, 24, 122, "gray"), ring(42, 34, 92, "bright", hollow=38),
        *[ring(43.4, y, y + 3, "steel_rivet", hollow=39) for y in (34, 62, 89, 118)],
        ring(32, 122, 132, "gray"), ring(20, 132, 138, "steel_rivet"),
        box(44, 138, 48, 68, 152, 72, "green_rivet"),
        drum("y", (100, 0, 96), 5, (3, 148), "copper", sides=10), box(56, 141, 92, 103, 147, 100, "copper"),
        drum("y", (10, 0, 100), 3.4, (3, 110), "steel", sides=10), box(10, 105, 57, 18, 111, 103, "steel"),
        *ladder(20, 4, 3, 125), *deck(122, 14, 98, 5.4, 30, gate=(18, 36)),
        *cabinet(72, 3, 4, 108, 40, 16), *console(84, 28, 4),
        box(0, 156, 0, 6, 160, 6, "gray"), box(0, 3, 0, 4, 156, 4, "gray"),
    ]
    motor = group([drum("y", c, 9, (152, 160), "graphite", "cyan", sides=10)], spin("y", c, 1.6), when=RUN)
    still = group([drum("y", c, 9, (152, 160), "graphite", "cyan", sides=10)], when=REST)
    window = group([box(52, 66, 16.4, 60, 82, 18.6, "hot", glow=True)], when=RUN)
    frame = group([box(50, 64, 17, 62, 84, 19, "graphite")])
    steam = puffs((100, 146, 96), 13, 3, 2.6, 3, "puff", (2, 0))
    return rig((7, 10, 7), group(solids), frame, window, motor, still, steam, lamp(106, 40, 10))


def precipitator():
    """A tall seeded tank with a slow rake and a cone bottom; white hydrate settles out. 7 x 11 x 7."""
    c = (56, 0, 60)
    ring = lambda r, a, b, tex, **k: drum("y", c, r, (a, b), tex, sides=24, **k)
    solids = [
        box(0, 0, 0, 112, 3, 112, "graphite"), *legs(56, 60, 34, 50),
        ring(9, 14, 24, "steel"), ring(20, 24, 36, "gray"), ring(32, 36, 48, "gray"),
        ring(44, 48, 154, "white"), *[ring(45.4, y, y + 3, "steel_rivet", hollow=42) for y in (48, 82, 116, 151)],
        ring(48, 154, 158, "gray", hollow=42), ring(46, 154, 164, "bright", hollow=44),
        box(10, 164, 55, 102, 170, 65, "steel"), box(46, 170, 50, 66, 176, 70, "green_rivet"),
        drum("x", (0, 10, 60), 4, (56, 112), "steel", sides=10),
        *ladder(14, 0, 3, 157, axis="z"), *deck(154, 15.4, 98, 0, 20),
        *cabinet(76, 3, 4, 108, 34, 18), *console(86, 22, 4),
    ]
    slurry = group([ring(43, 155, 158, "froth")])
    rake = group([box(20, 158, 58, 92, 160, 62, "bright"), box(54, 158, 24, 58, 160, 96, "bright"),
                  drum("y", c, 3, (158, 170), "bright", sides=8)], spin("y", c, 9), when=RUN)
    rest = group([box(20, 158, 58, 92, 160, 62, "bright"), box(54, 158, 24, 58, 160, 96, "bright")], when=REST)
    return rig((7, 11, 7), group(solids), slurry, rake, rest, lamp(106, 34, 10))


def calciner():
    """A long kiln turns on two riding rings, fired from a burner hood at one end. 12 x 6 x 5."""
    y, z = 52, 44
    shell = lambda r, a, b, tex, **k: drum("x", (0, y, z), r, (a, b), tex, sides=24, **k)
    solids = [
        box(0, 0, 0, 192, 3, 80, "graphite"),
        # burner hood and feed hood
        box(0, 3, 18, 30, 78, 70, "brick"), box(2, 78, 20, 28, 84, 68, "graphite"),
        box(162, 3, 18, 192, 78, 70, "gray"), box(166, 78, 34, 182, 96, 54, "gray"),
        *[box(x, 3, z - 22, x + 14, 26, z + 22, "steel_rivet") for x in (52, 126)],
        *cabinet(72, 3, 4, 112, 22, 14), *console(86, 14, 4),
        drum("y", (8, 0, 74), 3, (3, 44), "copper", sides=10),
    ]
    body = [shell(22, 30, 162, "cast"), *[shell(25, a, a + 8, "steel_rivet", hollow=21) for a in (55, 129)],
            shell(27, 92, 100, "brass", hollow=21)]
    body += [box(92, y - 29, z - 1.2, 100, y + 29, z + 1.2, "brass", turn=("x", 30 * k, (0, y, z))) for k in range(6)]
    turning = group(body, spin("x", (0, y, z), 5), when=RUN)
    still = group(body, when=REST)
    fire = group([box(8, 40, 17.2, 22, 62, 18.2, "fire", glow=True)], when=RUN)
    hatch = group([box(6, 38, 17.6, 24, 64, 18.4, "graphite")])
    dust = puffs((174, 90, 44), 6, 3, 3, 3, "smoke", (3, 0))
    return rig((12, 6, 5), group(solids), turning, still, hatch, fire, dust, lamp(108, 22, 7))


def cell():
    """One reduction cell of a potline: hooded steel pot, carbon anodes on a beam, busbar, exhaust stack. 4 x 7 x 9."""
    solids = [
        box(0, 0, 0, 64, 3, 144, "graphite"),
        *[box(4, 3, z, 60, 8, z + 8, "gray") for z in (10, 40, 70, 100)],
        box(6, 8, 6, 58, 30, 118, "cast_rivet"), box(8, 30, 8, 56, 34, 116, "brick"),
        # busbars run the full width so neighbouring cells join up
        box(0, 10, 0, 64, 15, 5, "bright"), box(0, 36, 118, 64, 42, 124, "bright"),
        box(8, 15, 1, 12, 56, 5, "bright"), box(52, 15, 1, 56, 56, 5, "bright"),
        # anode gantry
        *[box(x, 34, z, x + 4, 66, z + 4, "white") for x in (6, 54) for z in (6, 112)],
        box(6, 66, 6, 58, 72, 116, "white"), box(28, 72, 10, 36, 76, 112, "lamp_amber"),
        # duct and stack at the back
        box(24, 52, 116, 40, 62, 132, "gray"), drum("y", (32, 0, 134), 9, (3, 104), "gray", sides=14),
        drum("y", (32, 0, 134), 10.4, (104, 108), "graphite", sides=14), drum("y", (32, 0, 134), 6, (108, 112), "steel", sides=12),
        *cabinet(18, 3, 118, 46, 26, 126, "gray"),
    ]
    anodes = [box(x, 34, z, x + 18, 46, z + 20, "graphite") for x in (11, 35) for z in (14, 40, 66, 92)]
    anodes += [box(x + 7.5, 46, z + 8.5, x + 10.5, 66, z + 11.5, "steel") for x in (11, 35) for z in (14, 40, 66, 92)]
    lift = curve(8, [(0, 0), (6.5, -2.4), (7.2, 0), (8, 0)], ease=True)
    working = group(anodes, slide((0, 1, 0), lift), when=RUN)
    resting = group(anodes, when=REST)
    bath = group([box(9, 34, 9, 55, 35.2, 115, "hot", glow=True)], when=RUN)
    crust = group([box(9, 34, 9, 55, 35, 115, "stone")], when=REST)
    flame = [p for z in (27, 79) for p in puffs((32, 38, z), 3, 2, 1.6, 1.4, "spark", (2, 0))]
    smoke = puffs((32, 106, 134), 6, 3, 3.6, 4, "smoke", (0, 2))
    return rig((4, 7, 9), group(solids), working, resting, bath, crust, flame, smoke, lamp(58, 72, 8))


def caster():
    """A holding furnace pours into a chain of ingot moulds that creeps away, cooling as it goes. 12 x 5 x 4."""
    solids = [
        box(0, 0, 0, 192, 3, 64, "graphite"),
        box(2, 3, 8, 46, 56, 58, "brick"), box(0, 56, 6, 48, 62, 60, "cast_rivet"), box(10, 62, 24, 22, 80, 42, "graphite"),
        box(44, 38, 28, 66, 44, 40, "cast"),
        box(48, 3, 12, 188, 16, 18, "gray"), box(48, 3, 46, 188, 16, 52, "gray"),
        box(48, 16, 12, 188, 19, 16, "steel"), box(48, 16, 48, 188, 19, 52, "steel"),
        drum("z", (56, 16, 0), 10, (18, 46), "steel", sides=16), drum("z", (180, 16, 0), 10, (18, 46), "steel", sides=16),
        box(104, 3, 6, 112, 52, 10, "white"), box(104, 3, 54, 112, 52, 58, "white"), box(100, 52, 6, 116, 58, 58, "white"),
        *cabinet(140, 3, 4, 176, 22, 10), *console(152, 14, 4),
    ]
    step = slide((1, 0, 0), curve(2, [(0, 0), (1.2, 16), (2, 16)]))
    moulds = group([box(x, 22, 18, x + 14, 27, 46, "cast") for x in range(56, 168, 16)], step, when=RUN)
    fresh = group([box(x + 2, 27, 21, x + 12, 29, 43, "hot", glow=True) for x in (56, 72, 88)], step, when=RUN)
    cooled = group([box(x + 2, 27, 21, x + 12, 29.6, 43, "bright") for x in (104, 120, 136, 152)], step, when=RUN)
    idle = group([box(x, 22, 18, x + 14, 27, 46, "cast") for x in range(56, 184, 16)], when=REST)
    pour = group([box(62, 29, 32, 65, 40, 36, "hot", glow=True)],
                 swell((63.5, 40, 34), curve(2, [(0, 0), (1.2, 0), (1.3, 1), (1.9, 1), (2, 0)])), when=RUN)
    steam = puffs((110, 40, 32), 9, 3, 2.4, 2.6, "puff", (3, 0))
    return rig((12, 5, 4), group(solids), moulds, fresh, cooled, idle, pour, steam, lamp(8, 80, 33))


def mill():
    """A four-high stand squeezes warm slab into bright sheet and winds it up. 10 x 7 x 5."""
    solids = [
        box(0, 0, 0, 160, 3, 80, "graphite"),
        *[s for z in (14, 58) for s in (box(56, 3, z, 92, 96, z + 8, "green_rivet"), box(60, 96, z + 1, 88, 106, z + 7, "graphite"))],
        box(56, 96, 22, 92, 102, 58, "steel"), drum("y", (74, 0, 40), 7, (102, 112), "steel", sides=12),
        box(4, 3, 20, 52, 24, 60, "gray"), *[drum("z", (x, 28, 0), 4, (22, 58), "steel", sides=12) for x in (10, 24, 38, 50)],
        box(128, 3, 14, 152, 40, 22, "gray"), box(128, 3, 58, 152, 40, 66, "gray"),
        *cabinet(96, 3, 4, 124, 30, 12), *console(104, 20, 4),
    ]
    rolls = []
    for y, r, period in ((21, 9, 2.4), (39, 9, -1.4), (54, 6, 1.4), (73, 11, -2.4)):
        make = [drum("z", (74, y, 0), r, (22, 58), "bright", "steel", sides=20),
                box(73, y - r - .2, 21.6, 75, y + r + .2, 22.2, "graphite")]
        rolls += [group(make, spin("z", (74, y, 22), period), when=RUN), group(make, when=REST)]
    sheet = group([box(4, 32, 24, 56, 36, 56, "cast"), box(56, 46.8, 24, 92, 47.8, 56, "bright"), box(92, 46.8, 24, 140, 47.4, 56, "bright")])
    coil = [drum("z", (140, 34, 0), 15, (24, 56), "bright", "steel", sides=20), box(125, 33, 23.4, 155, 35, 24.2, "graphite")]
    winding = group(coil, spin("z", (140, 34, 24), 2), when=RUN)
    wound = group(coil, when=REST)
    mist = puffs((74, 50, 40), 12, 3, 1.8, 2, "puff", (4, 0))
    return rig((10, 7, 5), group(solids), sheet, rolls, winding, wound, mist, lamp(150, 40, 18))


def press():
    """A ram drives a hot billet through a die; rod comes out onto the runout table. 12 x 5 x 4."""
    solids = [
        box(0, 0, 0, 192, 3, 64, "graphite"),
        box(2, 3, 10, 24, 62, 54, "green_rivet"), box(70, 3, 10, 88, 62, 54, "green_rivet"),
        *[box(24, y, z, 70, y + 6, z + 6, "bright") for y in (18, 50) for z in (14, 44)],
        drum("x", (0, 37, 32), 15, (4, 34), "steel", sides=18), drum("x", (0, 37, 32), 13, (54, 70), "cast_rivet", sides=18),
        box(88, 3, 18, 188, 26, 46, "gray"), *[drum("z", (x, 28, 0), 3, (18, 46), "steel", sides=10) for x in range(96, 188, 14)],
        box(28, 62, 20, 70, 72, 44, "steel"), box(32, 72, 24, 56, 80, 40, "graphite"),
        *cabinet(100, 3, 4, 132, 22, 12), *console(110, 14, 4),
    ]
    push = curve(4, [(0, 0), (2.6, 20), (3.2, 20), (4, 0)], ease=True)
    ram = group([drum("x", (0, 37, 32), 7, (20, 36), "bright", sides=14)], slide((1, 0, 0), push), when=RUN)
    billet = group([drum("x", (0, 37, 32), 9, (52, 54), "hot", sides=14, glow=True)], when=RUN)
    idle = group([drum("x", (0, 37, 32), 7, (20, 36), "bright", sides=14)], when=REST)
    rods = group([box(88, 31, z, 180, 34, z + 3, "bright") for z in (23, 30.5, 38)],
                 swell((88, 32, 32), curve(4, [(0, 0), (2.6, 1), (3.6, 1), (4, 0)])), when=RUN)
    stock = group([box(96, 31, z, 184, 34, z + 3, "bright") for z in (23, 30.5, 38)], when=REST)
    return rig((12, 5, 4), group(solids), ram, billet, idle, rods, stock, lamp(12, 62, 30))


RIGS = {"alum_digester": digester, "alum_precipitator": precipitator, "alum_calciner": calciner,
        "alum_cell": cell, "alum_caster": caster, "alum_mill": mill, "alum_press": press}
BLOCKS = {f"{name}_t4": name for name in RIGS}
CELLS = "spun"
