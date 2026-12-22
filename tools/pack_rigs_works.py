"""A plate mill at the size of a real one: one block is about a metre, people walk between the machines.

Every machine here shares one frame: x runs down the line, the strip's middle is `MID`, its top is
`PASS`, the operator walks on the north side (small z) and the drives stand on the south side."""
from pack_rig_kit import box, curve, drum, group, puffs, rig, slide, spin, swell

RUN = ["run"]
B = 16  # one block
S0, S1 = 64, 128  # the strip, four blocks wide
MID, PASS, DECK = 96, 56, 32  # strip middle, strip top, walkway height
BEAT = 12  # seconds between slabs


def rail(x0, x1, z, y, tall=17):
    """A yellow handrail along x standing at height `y`."""
    n = max(1, round((x1 - x0) / 24))
    posts = [box(x0 + (x1 - x0 - 1.6) * k / n, y, z - .8, x0 + (x1 - x0 - 1.6) * k / n + 1.6, y + tall, z + .8, "brass") for k in range(n + 1)]
    return posts + [box(x0, y + h, z - .7, x1, y + h + 1.4, z + .7, "brass") for h in (tall * .5, tall)] + [box(x0, y, z - .4, x1, y + 2.4, z + .4, "hazard")]


def rail_z(z0, z1, x, y, tall=17):
    n = max(1, round((z1 - z0) / 24))
    posts = [box(x - .8, y, z0 + (z1 - z0 - 1.6) * k / n, x + .8, y + tall, z0 + (z1 - z0 - 1.6) * k / n + 1.6, "brass") for k in range(n + 1)]
    return posts + [box(x - .7, y + h, z0, x + .7, y + h + 1.4, z1, "brass") for h in (tall * .5, tall)]


def bolts(x, y, z, r, tex="bright"):
    return [drum("z", (x + a, y + b, 0), 1.5, (z - 1, z), tex, sides=6) for a in (-r, r) for b in (-r, r)]


def roll(at, z0, z1, r=24):
    """A wound coil: its ends show the turns as rings, some standing a little proud."""
    rings = [drum("z", (at[0], at[1], 0), a, (z0 - out, z1 + out), tex, hollow=b, sides=24) for a, b, out, tex in ((r, r - 3, 0, "steel"), (r - 3, r - 5, .5, "gray"), (r - 5, r - 9, .1, "steel"), (r - 9, r - 10.5, .6, "gray"), (r - 10.5, 11, .2, "steel"))]
    return rings + [box(at[0] - .7, at[1] + r - .8, z0 + .6, at[0] + .7, at[1] + r + .4, z1 - .6, "graphite")]


def deck(deep=46):
    """Six blocks of operator walkway, two blocks up, with legs and a rail on the open side."""
    legs = [box(x, 0, z, x + 3, DECK - 2, z + 3, "gray") for x in (3, 90) for z in (3, deep - 8)]
    return rig((6, 3, 3 if deep < 49 else 4), group([box(0, DECK - 2, 0, 96, DECK, deep, "vent"), box(0, DECK - 5, 0, 96, DECK - 2, 2, "gray"), box(0, DECK - 5, deep - 2, 96, DECK - 2, deep, "gray"), *legs, *rail(0, 96, 1.4, DECK)]))


def stairs():
    """Up to the walkway along x, eight steps."""
    steps = [box(k * 8, 4 * k + 2, 4, k * 8 + 9, 4 * k + 4, 30, "vent") for k in range(8)]
    sides = [box(k * 8, 4 * k - 1, z, k * 8 + 9, 4 * k + 5, z + 1.6, "gray") for k in range(8) for z in (2.4, 30)]
    rails = [box(k * 8, 4 * k + 19, z, k * 8 + 9, 4 * k + 24.4, z + 1.4, "brass") for k in range(8) for z in (2.4, 30)]
    posts = [box(k * 8 + 3, 4 * k + 4, z, k * 8 + 4.4, 4 * k + 20, z + 1.4, "brass") for k in (0, 2, 4, 6) for z in (2.4, 30)]
    return rig((4, 3, 2), group(steps + sides + rails + posts))


def table():
    """Six driven rollers with their bearings and motors."""
    still = [box(0, 8, 50, 96, PASS - 5, 57, "steel_rivet"), box(0, 8, 135, 96, PASS - 5, 142, "steel_rivet"), box(0, PASS - 5, 56, 96, PASS + 4, 59, "gray"), box(0, PASS - 5, 133, 96, PASS + 4, 136, "gray"),
             box(0, 2, 60, 96, 5, 132, "graphite"), *[box(x, 0, z, x + 8, 10, z + 11, "graphite") for x in (4, 44, 84) for z in (48, 133)],
             drum("x", (0, 14, 46), 2.4, (0, 96), "copper", sides=8), drum("x", (0, 20, 46), 1.8, (0, 96), "bright", sides=8)]
    moving = []
    for k in range(6):
        x = 8 + 16 * k
        at = (x, PASS - 5.4, 0)
        still += [box(x - 5, PASS - 11, 49, x + 5, PASS - .6, 50.4, "graphite"), drum("z", at, 3, (47.6, 49), "bright", sides=8)]
        still += [drum("z", at, 5, (150, 168), "graphite", "vent", sides=10), box(x - 5, 0, 152, x + 5, PASS - 10, 166, "gray"), drum("z", at, 5.4, (155, 156.4), "cyan", sides=10)]
        skids = [box(x - .6, at[1] + 5, S0 - 2 + 12 * j, x + .6, at[1] + 5.35, S0 + 2 + 12 * j, "graphite") for j in range(6)]
        moving.append(group([drum("z", at, 5.2, (59, 133), "steel", "bright", sides=12), drum("z", at, 2, (133, 150), "bright", sides=8), box(x - 2.6, at[1] - 2.6, 143, x + 2.6, at[1] + 2.6, 146, "gray"), *skids], spin("z", at, -1.7)))
        still.append(box(x + 6.4, PASS - 6, 60, min(96, x + 9.6), PASS - 3.4, 132, "graphite"))
    return rig((6, 4, 11), group(still), moving)


def furnace():
    """The reheating furnace: a steel box as big as a house, burners down its side, a lifting door."""
    L, N, S, H = 216, 20, 184, 136
    still = [box(0, 0, N, L, 10, S, "graphite"),
             box(0, 10, N, L, H, N + 20, "white"), box(0, 10, S - 20, L, H, S, "white"), box(0, H - 26, N + 20, L, H, S - 20, "white"), box(0, 10, N + 20, 14, H - 26, S - 20, "white"),
             box(14, 10, N + 20, L, PASS - 12, S - 20, "brick"), box(L - 14, PASS - 12, N + 20, L, H - 26, 52, "white"), box(L - 14, PASS - 12, 140, L, H - 26, S - 20, "white"), box(L - 14, PASS + 30, 52, L, H - 26, 140, "white"),
             # the glowing inside
             box(120, PASS - 12, 40, 121, H - 26, 164, "fire", glow=True), box(121, PASS - 12, 39.9, L - 14, H - 26, 41, "ember", glow=True), box(121, PASS - 12, 163, L - 14, H - 26, 164.1, "ember", glow=True), box(121, H - 27, 41, L - 14, H - 26, 163, "ember", glow=True),
             # door frame and its lifting gear
             box(L, 20, 44, L + 6, 152, 52, "steel_rivet"), box(L, 20, 140, L + 6, 152, 148, "steel_rivet"), box(L - 4, 148, 44, L + 8, 158, 148, "steel_rivet"), box(L, 88, 52, L + 1, 91, 140, "hazard"),
             *[drum("y", (L + 3, 0, z), 3, (128, 176), "bright", "graphite", sides=8) for z in (62, 130)]]
    for x in (*range(0, L - 8, 32), L):
        still += [box(max(0, x - 4), 10, N - 5, min(L, x + 4), H + 4, N, "steel_rivet"), box(max(0, x - 4), 10, S, min(L, x + 4), H + 4, S + 5, "steel_rivet"), box(max(0, x - 4), H, N, min(L, x + 4), H + 5, S, "steel_rivet")]
    fires = []
    for k, x in enumerate(range(16, L - 4, 32)):
        for y in (44, 84):
            still += [drum("z", (x, y, 0), 8, (N - 14, N), "graphite", "cast", sides=12), drum("z", (x, y, 0), 5, (N - 19, N - 14), "gray", sides=10), drum("z", (x + 9, y + 7, 0), 1.7, (N - 1, N), "spark", glow=True, sides=8)]
            still.append(box(x - 1.4, y + 5, N - 18, x + 1.4, 112, N - 15, "copper"))
        still += [box(x - 5, 60, N - 12, x + 5, 72, N, "gray"), drum("z", (x, 66, 0), 4, (N - 13, N - 12), "gauge", sides=10)]
    still += [drum("x", (0, 113, N - 16), 5, (0, L), "copper", sides=10), drum("x", (0, 124, N - 14), 6.5, (0, L), "bright", sides=10)]
    # waste gas main and stack
    still += [box(20, H + 5, 70, 70, H + 26, 122, "steel_rivet"), drum("y", (45, 0, 96), 20, (H + 26, 420), "white", "graphite", sides=20), *[drum("y", (45, 0, 96), 21, (y, y + 5), "steel", sides=20) for y in (176, 230, 284)],
              drum("x", (0, H + 20, 40), 12, (60, 200), "bright", "gray", sides=14), drum("x", (0, H + 20, 152), 12, (60, 200), "bright", "gray", sides=14), *[box(x, H, z, x + 5, H + 10, z + 16, "gray") for x in (90, 150) for z in (32, 144)]]
    lift = curve(BEAT, [(0, 40), (9.6, 40), (10.4, 0), (11.2, 0), (BEAT, 40)], ease=True)
    door = group([box(L - 1, PASS - 10, 53, L + 4, PASS + 32, 139, "white"), box(L + 4, PASS - 10, 53, L + 5, PASS - 4, 139, "hazard"), *[box(L + 4, PASS - 4, z, L + 6, PASS + 32, z + 4, "steel") for z in (58, 94, 130)], *[box(L + 2, PASS + 32, z - 1, L + 4, PASS + 80, z + 1, "graphite") for z in (62, 130)]], slide((0, 1, 0), lift))
    return rig((14, 9, 12), group(still), [door, *fires])


def gallery():
    """The burner gallery: a second walkway half way up the furnace, thirteen blocks long."""
    L = 208
    return rig((13, 6, 3), group([box(0, 62, 14, L, 64, 48, "vent"), *[box(x - 1.5, 0, z, x + 1.5, 62, z + 3, "gray") for x in (6, 104, 202) for z in (16, 44)],
                                  box(0, 58, 14, L, 62, 16, "gray"), *rail(0, L, 15, 64), *rail_z(15, 48, 1, 64), *rail_z(15, 48, L - 1, 64)]))


def stand():
    """A four-high rolling stand, eleven blocks tall, with its gearbox and motor behind it."""
    X = 48
    still, moving = [], []
    for z0, z1, out in ((30, 56, -1), (136, 162, 1)):
        face = z0 if out < 0 else z1
        still += [box(8, 0, z0, 26, 152, z1, "white"), box(70, 0, z0, 88, 152, z1, "white"), box(8, 152, z0, 88, 178, z1, "white"), box(26, 0, z0, 70, 5, z1, "graphite"),
                  box(4, 0, z0 - 3, 92, 8, z1 + 3, "graphite"), box(26, 124, z0 + 2, 70, 152, z1 - 2, "steel_rivet"), drum("y", (X, 0, (z0 + z1) / 2), 11, (112, 126), "bright", sides=14)]
        for x0, x1 in ((8, 26), (70, 88)):  # ribs that break up the tall posts
            a, b = sorted((face, face + 2 * out))
            still += [box(x0 + 1, 10, a, x0 + 4, 176, b, "steel_rivet"), box(x1 - 4, 10, a, x1 - 1, 176, b, "steel_rivet"), *[box(x0 + 4, y, a, x1 - 4, y + 3, b, "steel") for y in (44, 90, 134)]]
        a, b = sorted((face, face + 3 * out))
        still += [box(12, 158, a, 84, 172, b, "steel_rivet"), box(8.2, 146, a, 26, 149, b, "hazard"), box(70, 146, a, 87.8, 149, b, "hazard"), box(8.2, 10, a, 26, 16, b, "hazard"), box(70, 10, a, 87.8, 16, b, "hazard")]
        # bearing blocks in the window
        for y, r in ((21, 15), (48, 7), (66, 7), (93, 15)):
            still.append(box(28, y - r, z0 + 3, 68, y + r, z1 - 3, "cast_rivet" if r > 9 else "steel_rivet"))
            still.append(drum("z", (X, y, 0), r * .55, sorted((face - 3 * out, face + 5 * out)), "gray", "graphite", sides=12))
    # tie beams, hydraulic heads, the gap gauge and stand sign
    still += [box(12, 156, 56, 28, 174, 136, "steel_rivet"), box(68, 156, 56, 84, 174, 136, "steel_rivet"), box(34, 163, 26, 62, 171, 27, "screen", glow=True), box(6, 174, 29, 90, 175.6, 30, "cyan", glow=True),
              *[drum("y", (X, 0, z), 13, (178, 200), "steel", "graphite", sides=16) for z in (43, 149)], *[drum("y", (X, 0, z), 14, (184, 187), "brass", sides=16) for z in (43, 149)],
              box(4, 178, 20, 92, 180, 172, "vent"), *rail(4, 92, 21, 180), *rail(4, 92, 171, 180), *rail_z(21, 171, 5, 180), *rail_z(21, 171, 91, 180),
              drum("z", (28, 190, 0), 3, (40, 152), "copper", sides=8), drum("z", (68, 190, 0), 3, (40, 152), "copper", sides=8)]
    still += [box(89, 6, 34, 90.6, 196, 35.6, "brass"), box(89, 6, 48, 90.6, 196, 49.6, "brass"), *[box(89, y, 35, 90.4, y + 1.2, 49, "brass") for y in range(12, 180, 8)]]  # ladder
    # spray bars and entry guides
    still += [*[drum("z", (x, y, 0), 2.4, (58, 134), "bright", sides=8) for x, y in ((14, 84), (82, 84), (14, 36), (82, 36))], *[box(x, PASS - 4, z, x + 24, PASS + 8, z + 4, "gray") for x in (-1, 73) for z in (57, 131)]]
    for y, r, way, sleeve in ((21, 17.5, -1, "steel"), (48, 7.8, 1, "bright"), (66, 7.8, -1, "bright"), (93, 17.5, 1, "steel")):
        at = (X, y, 0)
        marks = [box(X - .7, y + r - .3, 62 + 22 * j, X + .7, y + r + .15, 74 + 22 * j, "graphite") for j in range(3)] + [box(X - .7, y - r - .15, 62 + 22 * j, X + .7, y - r + .3, 74 + 22 * j, "graphite") for j in range(3)]
        solids = [drum("z", at, r, (59, 133), sleeve, "gray", sides=20), *marks]
        if r < 9:
            solids += [drum("z", at, 4, (133, 212), "steel", sides=10), drum("z", at, 6.6, (164, 174), "brass", sides=10), drum("z", at, 6.6, (200, 210), "brass", sides=10), box(X - 1.5, y + 3, 176, X + 1.5, y + 5, 198, "hazard")]
        moving.append(group(solids, spin("z", at, -way * 1.5 * r / 7.8)))
    # drive train: gearbox, couplings and a motor taller than a person
    still += [box(6, 0, 212, 90, 14, 330, "graphite"), box(14, 14, 212, 82, 92, 250, "steel_rivet"), box(10, 48, 211, 86, 54, 251, "gray"), box(22, 92, 218, 74, 98, 244, "gray"), *[box(12 + 18 * k, 54, 210, 16 + 18 * k, 58, 252, "bright") for k in range(5)],
              drum("z", (X, 57, 0), 33, (268, 322), "white", "vent_white", sides=20), *[drum("z", (X, 57, 0), 34.4, (z, z + 4), "steel", sides=20) for z in (268, 293, 318)], box(18, 14, 272, 78, 34, 318, "gray"), box(30, 88, 276, 66, 104, 314, "vent_white"), drum("z", (X, 57, 0), 34.8, (281, 283), "cyan", glow=True, sides=20),
              drum("z", (X, 57, 0), 14, (322, 330), "graphite", "vent", sides=14)]
    moving.append(group([drum("z", (X, 57, 0), 6, (250, 268), "bright", sides=10), drum("z", (X, 57, 0), 13, (256, 262), "brass", sides=14), *[box(X - 12 + 20 * j, 55, 255, X - 8 + 20 * j, 59, 263, "graphite") for j in range(2)]], spin("z", (X, 57, 0), .8)))
    return rig((6, 12, 21), group(still), moving + puffs((X - 34, PASS + 10, MID), 70, 9, 3, 2.6, "puff", (-14, -22)) + puffs((X + 34, PASS + 8, MID + 14), 60, 8, 2.6, 2.2, "puff", (16, -30)))


def cooling():
    """Water curtains over twelve blocks of table."""
    still = []
    for x in (2, 66, 130, 184):
        still += [box(x, 0, 38, x + 7, 118, 45, "steel_rivet"), box(x, 0, 172, x + 7, 118, 179, "steel_rivet"), box(x, 108, 38, x + 7, 118, 179, "steel_rivet"), box(x - 2, 0, 35, x + 9, 6, 48, "graphite"), box(x - 2, 0, 169, x + 9, 6, 182, "graphite")]
    still += [box(0, 118, 36, 192, 121, 40, "gray"), box(0, 118, 176, 192, 121, 180, "gray"), drum("x", (0, 129, 158), 10, (0, 192), "bright", "gray", sides=14), drum("x", (0, 126, 60), 6, (0, 192), "copper", sides=12), *[drum("x", (0, 129, 158), 11, (x, x + 4), "steel", sides=14) for x in (20, 84, 148)]]
    falls = []
    for k in range(12):
        x = 10 + 15.6 * k
        still += [drum("z", (x, 98, 0), 4.6, (58, 134), "white", "cyan", sides=10), box(x - 1.6, 98, 134, x + 1.6, 128, 140, "bright"), box(x - 1.6, 126, 138, x + 1.6, 130, 158, "bright"), box(x - 1, 91.6, 62, x + 1, 94, 130, "graphite")]
        for j in range(9):
            z = 65 + 7.4 * j
            falls.append(group([box(x - .5, y, z, x + .5, y + 9, z + 1.6, "light" if (j + n) % 3 == 0 else "cyan") for n, y in enumerate((58, 70, 82))], slide((0, -1, 0), curve(.36, [(0, 0), (.36, 10)], phase=.036 * ((3 * j + 5 * k) % 10))), when=RUN))
    steam = [g for k in range(4) for g in puffs((24 + 48 * k, PASS + 4, MID - 20 + 14 * (k % 3)), 80, 7, 4, 2.8, "puff", (18, -26))]
    return rig((12, 9, 12), group(still), falls, steam)


def coiler():
    """Winds each strip into a coil two blocks across and sends it down the conveyor on a car."""
    hub = (112, 46, MID)
    still = [box(0, 0, 40, 160, 6, 176, "graphite"), *[box(6, 6, z, 60, 108, z + 14, "white") for z in (42, 136)], box(6, 92, 42, 60, 112, 150, "white"), box(4, 98, 40, 62, 101, 152, "cyan", glow=True), *[box(6, 10, z, 60, 16, z + 1, "hazard") for z in (41, 150)],
             box(56, PASS - 6, 58, 86, PASS - 3, 134, "steel"), *[drum("y", (x, 0, z), 5, (112, 132), "bright", "graphite", sides=10) for x in (20, 46) for z in (52, 140)],
             box(88, 6, 140, 138, 96, 176, "white"), box(86, 40, 138.6, 140, 44, 177, "steel_rivet"), box(94, 74, 139, 132, 90, 140, "screen", glow=True), drum("z", hub, 20, (138, 142), "graphite", sides=16), drum("z", hub, 24, (176, 224), "white", "vent_white", sides=18), *[drum("z", hub, 25.4, (z, z + 4), "steel", sides=18) for z in (180, 214)], box(94, 0, 178, 130, 26, 222, "gray"),
             box(60, 0, 74, 288, 5, 80, "steel_rivet"), box(60, 0, 112, 288, 5, 118, "steel_rivet"), box(144, 5, 60, 288, 6, 132, "vent")]
    pinch = [group([drum("z", (x, y, 0), 7.4, (57, 135), "bright", "graphite", sides=14), box(x - .7, y + 7, 64, x + .7, y + 7.6, 128, "graphite")], spin("z", (x, y, 0), way * .5)) for x in (20, 44) for y, way in ((PASS - 9, -1), (PASS + 7, 1))]
    coil = roll(hub, S0 + 1, S1 - 1)
    grow = swell(hub, curve(BEAT, [(0, .48), (9, 1), (10.4, 1), (10.41, .001), (BEAT - .01, .001), (BEAT, .48)]))
    winding = group(coil, spin("z", hub, 1), grow, when=RUN)
    mandrel = group([drum("z", hub, 10, (58, 138), "bright", "graphite", sides=12), box(hub[0] - 9, hub[1] - 1.6, 57, hub[0] + 9, hub[1] + 1.6, 58, "graphite")], spin("z", hub, 1))
    away = slide((1, 0, 0), curve(BEAT, [(0, 26), (7, 176), (10.39, 176), (10.4, 0), (BEAT, 26)]))
    car = [box(hub[0] - 22, 5, 72, hub[0] + 22, 10, 120, "hazard"), *[box(hub[0] + a, 10, 74, hub[0] + a + 8, 25, 118, "gray") for a in (-20, 12)]]
    sent = group(coil, away, when=RUN)
    return rig((18, 9, 14), group(still), pinch, [mandrel, winding, sent, group(car, away)])


def strip(spans=((192, 368, 13, "hot"), (368, 560, 9, "hot"), (560, 656, 6, "hot"), (656, 752, 4, "fire"), (752, 896, 2.6, "dull"), (896, 1072, 2.6, "steel"))):
    """The steel itself: every slab leaves the furnace thick and slow, and ends thin and fast.

    A span is its start, its end, the thickness and the colour; stands sit where one ends and the next begins."""
    work = [(b - a) * h for a, b, h, _ in spans]
    pace = 2 * BEAT / sum(work)
    times = [0]
    for w in work:
        times.append(times[-1] + w * pace)
    path = list(zip(times, [s[0] for s in spans] + [spans[-1][1]]))
    step = .5
    out = []
    for slab in range(2):
        for k in range(18):
            phase = (-(slab * BEAT + k * step)) % (2 * BEAT)
            for (a, b, h, tex), t0, t1 in zip(spans, times, times[1:]):
                half = (b - a) / (t1 - t0) * step / 2 + .15
                e = 1e-3
                keys = [(0, 1 if t0 == 0 else 0)] + ([(t0 - e, 0), (t0, 1)] if t0 else []) + ([(t1 - e, 1), (t1, 0), (2 * BEAT, 0)] if t1 < 2 * BEAT - e else [(2 * BEAT, 1)])
                # thinner pieces lie on the same rollers
                solid = box(-half, PASS, S0, half, PASS + h, S1, tex, glow=tex != "steel")
                out.append(group([solid], swell((0, PASS, MID), curve(2 * BEAT, keys, phase=phase)), slide((1, 0, 0), curve(2 * BEAT, path, phase=phase)), when=RUN))
    return rig((-(-spans[-1][1] // B), 5, 8), out)


def crane():
    """The overhead crane: spans the hall, walks its length, carries a coil on a hook."""
    wide = 34 * B
    slow = lambda keys: slide((1, 0, 0), curve(48, keys, ease=True))
    travel = slow([(0, 0), (4, 0), (20, 20 * B), (28, 20 * B), (44, 0), (48, 0)])
    bridge = [*[box(x, 0, 6, x + 14, 26, wide - 6, "brass") for x in (0, 50)], *[box(x - .3, 10, 7, x + 14.3, 14, wide - 7, "hazard") for x in (0, 50)], *[box(x, 26, 8, x + 3, 28, wide - 8, "steel") for x in (5, 55)],
              *[box(-8, -4, z, 72, 14, z + 16, "graphite") for z in (0, wide - 16)], *[drum("z", (x, -4, 0), 7, (z + 4, z + 11), "steel", sides=12) for x in (4, 60) for z in (0, wide - 16)],
              box(14, -26, 60, 50, 0, 100, "white"), box(13.4, -20, 59.4, 50.6, -6, 90, "screen", glow=True), *rail_z(10, wide - 10, 66, 26)]
    trolley = [box(-2, 28, 0, 66, 38, 56, "steel_rivet"), drum("x", (0, 46, 20), 9, (8, 56), "steel", "graphite", sides=14), box(10, 38, 36, 40, 54, 52, "vent_white"), box(44, 38, 38, 60, 50, 52, "gray")]
    ropes = [box(x, -120, z, x + 1.4, 40, z + 1.4, "graphite") for x in (24, 38) for z in (18, 28)]
    tongs = [box(18, -134, 12, 46, -120, 36, "brass"), box(17.6, -131, 11.6, 46.4, -127, 36.4, "hazard"), *[box(28, -178, z, 36, -134, z + 4, "graphite") for z in (-12, 56)], box(28, -138, -12, 36, -132, 60, "graphite"), *[box(28, -178, z, 36, -172, z + 12, "graphite") for z in (-12, 48)]]
    load = [*roll((32, -172), -6, 54)]
    across = slide((0, 0, 1), curve(48, [(0, 380), (4, 380), (20, 330), (28, 330), (44, 380), (48, 380)], ease=True))
    return rig((5, 3, 34), group([box(0, 0, 0, .1, .1, .1, "graphite")]), [group(bridge, travel), group(trolley + ropes + tongs + load, across, travel)])


def coils():
    """Finished coils in the yard, four below and three on top."""
    ring = lambda x, y: [*roll((x, y), 3, 61), *[drum("z", (x, y, 0), 24.4, (z, z + 2), "graphite", sides=24, hollow=23) for z in (18, 44)]]
    still = [box(0, 0, 0, 208, 3, 64, "graphite")] + [s for k in range(4) for s in ring(26 + 52 * k, 28)] + [s for k in range(3) for s in ring(52 + 52 * k, 69)]
    still += [box(26 + 52 * k + a, 3, 8, 26 + 52 * k + a + 6, 10, 56, "timber") for k in range(4) for a in (-18, 12)]
    return rig((13, 6, 4), group(still))


def cabinets():
    """A run of drive cabinets."""
    still = [box(0, 0, 0, 128, 3, 18, "graphite")]
    for k in range(8):
        x = 16 * k
        still += [box(x + .4, 3, 1, x + 15.6, 40, 17, "white"), box(x + 2, 8, .4, x + 14, 18, 1, "vent_white"), box(x + 3, 26, .4, x + 13, 35, 1, "screen", glow=True), box(x + 12, 21, .2, x + 13.4, 23.4, 1, "lamp_green", glow=True), box(x + 4, 40, 6, x + 12, 44, 13, "gray")]
    return rig((8, 3, 2), group(still))


def bridge():
    """A crossing over the line, stairs at both ends."""
    y, z0, z1 = 112, 2, 196
    still = [box(8, y - 3, z0, 44, y, z1, "vent"), box(8, y - 8, z0, 11, y, z1, "steel_rivet"), box(41, y - 8, z0, 44, y, z1, "steel_rivet"), *rail_z(z0, z1, 9, y), *rail_z(27, z1, 43, y)]
    still += [box(x, 0, z, x + 4, y - 3, z + 4, "gray") for x in (8, 40) for z in (z0, z1 - 4)]
    for k in range(20):
        a = DECK + 4 * k
        if a < y:
            still += [box(44 + 7 * (19 - k), a, 3, 52 + 7 * (19 - k), a + 2, 25, "vent"), *[box(44 + 7 * (19 - k), a - 3, z, 52 + 7 * (19 - k), a + 4, z + 1.4, "gray") for z in (2, 25)], *[box(44 + 7 * (19 - k), a + 17, z, 52 + 7 * (19 - k), a + 22.4, z + 1.4, "brass") for z in (2, 25)]]
    return rig((12, 8, 13), group(still))


RIGS = {"works_deck": deck, "works_deck_wide": lambda: deck(62), "works_stairs": stairs, "works_table": table, "works_furnace": furnace, "works_gallery": gallery, "works_stand": stand, "works_cooling": cooling, "works_coiler": coiler,
        "works_strip": strip, "works_crane": crane, "works_coils": coils, "works_cabinets": cabinets, "works_bridge": bridge}
