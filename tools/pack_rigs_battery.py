"""Full-size machines of the battery plant, one block to the metre: planetary mixer, coating line,
roll press, slitter, winder, filling glovebox, formation racks and pack line."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, swell, swing
from pack_rigs_chip import RUN, cabinet, console


def rails(x0, x1, y, z0, z1):
    """A guard rail round a deck: posts every two blocks and one bar front and back."""
    out = []
    for z in (z0, z1 - 1):
        out.append(box(x0, y + 15, z, x1, y + 16.2, z + 1, "lamp_amber"))
        out += [box(x, y, z, x + 1, y + 15, z + 1, "gray") for x in range(int(x0), int(x1) - 1, 32)]
        out.append(box(x1 - 1, y, z, x1, y + 15, z + 1, "gray"))
    return out


def roll(x, y, z0, z1, r, tex="coil_across", cap="steel", period=2.0, back=False):
    """A turning roll across the line, and the same roll at rest."""
    make = lambda: [drum("z", (x, y, 0), r, (z0, z1), tex, cap, sides=20),
                    box(x - .8, y - r - .2, z0 - .4, x + .8, y + r + .2, z0 + .2, "graphite")]
    turning = group(make(), spin("z", (x, y, z0), -period if back else period), when=RUN)
    still = group(make(), when=["idle", "fault"])
    return [turning, still]


def stand(x, y, z, w=6):
    """A side frame holding a roll at height `y`."""
    return [box(x - w, 0, z, x + w, 6, z + 6, "graphite"), box(x - w * .6, 6, z + 1, x + w * .6, y + 4, z + 5, "white"),
            drum("z", (x, y, 0), 3, (z - .5, z + 6.5), "steel", sides=12)]


def mixer():
    """A planetary mixer: the paddles circle inside a tall tank under a powder hopper. 8 x 10 x 8."""
    c = (56, 0, 64)
    ring = lambda r, a, b, tex, **k: drum("y", c, r, (a, b), tex, sides=24, **k)
    solids = [
        box(0, 0, 0, 128, 4, 128, "graphite"), box(2, 4, 2, 126, 4.6, 126, "gray"),
        # tank on a skirt, with a collar and a lid
        ring(38, 4.6, 14, "gray", hollow=30), ring(36, 14, 72, "bright", hollow=33), ring(38, 24, 28, "steel_rivet", hollow=36),
        ring(38, 56, 60, "steel_rivet", hollow=36), ring(39, 72, 76, "steel_rivet", hollow=12),
        # drive head on two columns
        box(8, 4.6, 56, 18, 140, 72, "white"), box(94, 4.6, 56, 104, 140, 72, "white"), box(8, 140, 44, 104, 156, 84, "white"),
        box(10, 156, 46, 102, 160, 82, "graphite"), box(8, 144, 43.4, 104, 147, 44, "cyan", glow=True),
        drum("y", c, 12, (112, 140), "steel", sides=16),
        # hopper and the pipes feeding it
        drum("y", (30, 0, 26), 16, (112, 146), "bright", sides=20), drum("y", (30, 0, 26), 10, (100, 112), "steel", sides=16),
        drum("y", (30, 0, 26), 3, (76, 100), "steel", sides=10), box(27, 4.6, 8, 33, 118, 14, "gray"), box(27, 112, 14, 33, 118, 20, "gray"),
        drum("y", (112, 0, 112), 4, (4.6, 120), "copper", sides=10), drum("z", (112, 120, 0), 4, (64, 112), "copper", sides=10),
        box(56, 117, 61, 112, 123, 67, "copper"),
        *cabinet(106, 4.6, 4, 126, 52, 30), *console(110, 34, 4),
        # access deck and ladder at the back
        box(4, 62, 104, 100, 66, 124, "gray"), *rails(4, 100, 66, 104, 124),
        *[box(x, 4.6, z, x + 4, 62, z + 4, "steel") for x in (6, 94) for z in (106, 118)],
        *[box(108, y, 116, 122, y + 1.4, 118, "bright") for y in range(10, 66, 8)],
        box(107, 4.6, 116, 108.4, 80, 118, "steel"), box(121.6, 4.6, 116, 123, 80, 118, "steel"),
    ]
    port = group([drum("z", (56, 44, 0), 9, (25.5, 29), "steel", hollow=6.5, sides=16), drum("z", (56, 44, 0), 6.5, (27, 28.4), "violet", sides=16, glow=True)])
    arm = group([box(36, 90, 60, 76, 96, 68, "steel"), drum("y", (40, 0, 64), 2.4, (20, 90), "bright", sides=8), drum("y", (72, 0, 64), 2.4, (20, 90), "bright", sides=8),
                 box(32, 20, 62, 48, 32, 66, "bright"), box(64, 20, 62, 80, 32, 66, "bright")], spin("y", c, 3), when=RUN)
    shaft = group([drum("y", c, 6, (96, 112), "bright", sides=12)])
    dust = puffs((30, 100, 40), 10, 3, 3, 2.4, "puff", (1, 1))
    motor = group([drum("y", (80, 0, 64), 9, (156, 160), "graphite", "cyan", sides=12)], spin("y", (80, 0, 64), 1.5), when=RUN)
    return rig((8, 10, 8), group(solids), port, shaft, arm, motor, dust, lamp(12, 156, 50))


def coater():
    """Foil unwinds, takes its slurry, crawls through a long oven and winds up again. 30 x 8 x 6."""
    solids = [
        box(0, 0, 0, 480, 3, 96, "graphite"),
        # coating head
        box(64, 3, 12, 112, 34, 84, "white"), box(72, 34, 18, 104, 40, 78, "steel"), box(80, 62, 16, 96, 74, 80, "bright"),
        box(84, 52, 20, 92, 62, 76, "violet"), box(70, 3, 80, 76, 90, 86, "gray"), box(100, 3, 80, 106, 90, 86, "gray"), box(70, 84, 16, 106, 90, 86, "white"),
        drum("y", (88, 0, 90), 4, (3, 74), "copper", sides=10), box(86, 72, 76, 90, 76, 92, "copper"),
        *cabinet(66, 3, 4, 110, 30, 12), *console(78, 22, 4),
        # drying oven in bays
        box(128, 3, 14, 384, 26, 82, "gray"), box(128, 56, 14, 384, 92, 82, "white"), box(128, 26, 76, 384, 56, 82, "white"),
        box(128, 26, 14, 132, 56, 76, "white"), box(380, 26, 14, 384, 56, 76, "white"), box(130, 92, 16, 382, 96, 80, "graphite"),
        box(128, 58, 13.4, 384, 60, 14.2, "cyan", glow=True),
    ]
    for k in range(8):
        x = 128 + 32 * k
        solids += [box(x + 15, 26, 14, x + 17, 56, 16, "steel"), box(x - .5, 3, 13.4, x + .5, 92, 82.6, "gray"),
                   box(x + 6, 66, 13.4, x + 26, 80, 14.2, "vent_white"), box(x + 10, 8, 13.4, x + 22, 18, 14.2, "vent_white")]
    for x in (160, 256, 352):
        solids += [drum("y", (x, 0, 48), 11, (96, 124), "bright", sides=16), drum("y", (x, 0, 48), 14, (124, 128), "graphite", sides=16)]
    solids += [drum("x", (0, 112, 66), 6, (150, 440), "steel", sides=12), box(432, 3, 62, 440, 112, 70, "gray")]
    glow = [group([box(134 + 32 * k, 52, 18, 154 + 32 * k, 55, 74, "hot", glow=True)], when=RUN) for k in range(8)]
    web = group([box(24, 42, 20, 466, 42.8, 76, "bright"), box(92, 42.8, 22, 466, 43.2, 74, "graphite")])
    rolls = []
    for x, r, t in ((24, 20, "coil_across"), (456, 24, "graphite")):
        rolls += roll(x, 30 if r == 20 else 30, 20, 76, r, t)
        solids += [*stand(x, 30, 8, 8), *stand(x, 30, 80, 8)]
    for x in (52, 118, 396, 424):
        rolls += roll(x, 38, 18, 78, 4.4, "bright", "steel", .8)
        solids += [*stand(x, 38, 10, 4), *stand(x, 38, 78, 4)]
    mist = [p for x in (160, 256, 352) for p in puffs((x, 127, 48), 1, 3, 3, 5, "puff", (8, 0))]
    return rig((30, 8, 6), group(solids), web, glow, rolls, mist, lamp(118, 90, 20))


def calender():
    """Two great polished rolls squeeze the coated foil between tall frames. 8 x 7 x 6."""
    solids = [
        box(0, 0, 0, 128, 4, 96, "graphite"),
        *[s for z in (14, 72) for s in (box(44, 4, z, 84, 100, z + 10, "green_rivet"), box(48, 100, z + 1, 80, 108, z + 9, "graphite"),
                                        drum("y", (64, 0, z + 5), 6, (108, 112), "steel", sides=12))],
        box(52, 92, 24, 76, 100, 72, "steel"),
        *cabinet(96, 4, 4, 124, 44, 14), *console(104, 30, 4),
    ]
    rolls = roll(64, 32, 24, 72, 16, "bright", "steel", 1.6) + roll(64, 66, 24, 72, 16, "bright", "steel", 1.6, back=True)
    for x in (12, 116):
        solids += [*stand(x, 48, 18, 8), *stand(x, 48, 72, 8)]
        rolls += roll(x, 48, 28, 68, 11 if x < 64 else 13, "graphite", "steel", 1.2)
    web = group([box(12, 48.6, 30, 116, 49.2, 66, "graphite")])
    hit = puffs((64, 50, 28), 8, 2, 1.2, 1, "spark", (6, 0))
    return rig((8, 7, 6), group(solids), web, rolls, hit, lamp(118, 44, 8))


def slitter():
    """Spinning knives part one wide web into strips that wind up side by side. 8 x 5 x 5."""
    solids = [
        box(0, 0, 0, 128, 4, 80, "graphite"),
        *cabinet(44, 4, 12, 84, 28, 68), box(46, 28, 10, 82, 64, 14, "white"), box(46, 28, 66, 82, 64, 70, "white"),
        box(46, 64, 10, 82, 72, 70, "white"), box(48, 72, 12, 80, 80, 68, "graphite"), box(46, 66, 9.4, 82, 68, 10.2, "cyan", glow=True),
        *cabinet(92, 4, 4, 124, 30, 10), *console(100, 22, 4),
    ]
    for x in (14, 114):
        solids += [*stand(x, 30, 14, 8), *stand(x, 30, 62, 8)]
    supply = roll(14, 30, 22, 60, 13, "graphite", "steel", 1.4)
    wound = [r for n in range(4) for r in roll(114, 30, 21 + 10 * n, 29 + 10 * n, 10, "graphite", "copper", 1.1)]
    web = group([box(14, 42, 22, 56, 42.6, 60, "graphite"), *[box(56, 39.6, 22 + 10 * n, 114, 40.2, 29 + 10 * n, "graphite") for n in range(4)]])
    knives = [group([drum("z", (64, y, 0), 6, (z, z + 1), "bright", sides=16), box(58, y - .5, z - .2, 70, y + .5, z + 1.2, "steel")],
                    spin("z", (64, y, z), .5), when=RUN) for y in (34, 47) for z in (20.5, 30.5, 40.5, 50.5, 59.5)]
    return rig((8, 5, 5), group(solids), web, supply, wound, knives, lamp(52, 72, 20))


def winder():
    """A turret of mandrels winds two electrodes and a separator into tight cores. 8 x 5 x 4."""
    c = (80, 34, 0)
    solids = [
        box(0, 0, 0, 128, 4, 64, "graphite"), *cabinet(4, 4, 34, 124, 22, 60), box(4, 22, 50, 124, 72, 60, "white"), box(6, 72, 48, 122, 76, 62, "graphite"),
        box(4, 68, 49.4, 124, 70, 50.2, "cyan", glow=True), box(4, 76, 52, 40, 80, 58, "steel"),
        *console(108, 30, 34), box(104, 22, 34, 122, 42, 40, "gray"), box(36, 4, 8, 120, 8, 34, "steel"),
    ]
    rolls = []
    for x, y, t in ((16, 60, "coil_across"), (16, 34, "graphite"), (36, 68, "bright")):
        rolls += roll(x, y, 30, 50, 9, t, "steel", 1.3)
    webs = group([box(16, 50.6, 34, 70, 51.2, 46, "coil_across"), box(16, 24.6, 34, 70, 25.2, 46, "graphite"), box(36, 58.6, 34, 70, 59.2, 46, "bright")])
    turret = group([drum("z", c, 18, (46, 50), "steel", sides=24),
                    *[drum("z", (80 + 11 * math.cos(a), 34 + 11 * math.sin(a), 0), 5, (32, 46), "coil_across", "copper", sides=14) for a in (math.tau * k / 3 for k in range(3))]],
                   spin("z", (80, 34, 48), 6), when=RUN)
    rest = group([drum("z", c, 18, (46, 50), "steel", sides=24)], when=["idle", "fault"])
    tray = group([drum("y", (44 + 14 * n, 0, 18), 4.6, (8, 20), "coil_across", "bright", sides=14) for n in range(5)])
    return rig((8, 5, 4), group(solids), rolls, webs, turret, rest, tray, lamp(10, 76, 40))


def filler():
    """A sealed glovebox where needles dose the electrolyte into a row of cans. 10 x 6 x 5."""
    solids = [
        box(0, 0, 0, 160, 3, 80, "graphite"), *cabinet(4, 3, 12, 156, 24, 68),
        box(4, 24, 62, 156, 72, 68, "white"), box(4, 24, 12, 10, 72, 62, "white"), box(150, 24, 12, 156, 72, 62, "white"), box(4, 72, 12, 156, 80, 68, "white"),
        box(10, 72, 11.4, 150, 74, 12.2, "cyan", glow=True), box(20, 70, 30, 140, 72, 40, "light", glow=True),
        *[box(x - .8, 24, 12, x + .8, 72, 13.6, "steel") for x in range(10, 151, 28)],
        box(10, 44, 12, 150, 45.6, 13.4, "steel"), box(10, 24, 30, 150, 26, 46, "steel"),
        drum("y", (130, 0, 56), 10, (80, 96), "bright", sides=16), drum("y", (30, 0, 56), 6, (80, 96), "steel", sides=12),
        drum("x", (0, 90, 56), 3, (30, 130), "copper", sides=10), *console(136, 14, 12),
    ]
    ports = [drum("z", (x, 36, 0), 5, (9, 12.4), "graphite", hollow=3.4, sides=14) for x in (38, 66, 94, 122)]
    step = curve(4, [(0, 0), (2.4, 0), (4, 16)])
    cans = group([box(x, 26, 34, x + 8, 40, 42, "bright", up="copper") for x in range(20, 132, 16)], slide((1, 0, 0), step))
    plunge = slide((0, 1, 0), curve(4, [(0, 0), (.8, -8), (1.8, -8), (2.4, 0), (4, 0)], ease=True))
    needles = group([box(20, 56, 34, 124, 60, 42, "graphite"), *[drum("y", (x + 4, 0, 38), 1, (46, 56), "bright", sides=8) for x in range(20, 116, 16)]], plunge)
    fluid = group([drum("y", (x + 4, 0, 38), .6, (40, 46), "cyan", sides=6, glow=True) for x in range(20, 116, 16)], swell((68, 42, 38), curve(4, [(0, 0), (.8, 0), (1, 1), (1.7, 1), (1.9, 0), (4, 0)])), when=RUN)
    return rig((10, 6, 5), group(solids), group(ports), cans, needles, fluid, lamp(150, 80, 20))


def formation():
    """Racks of cells charging and discharging, their lamps chasing, a stacker crane in front. 14 x 10 x 5."""
    solids = [box(0, 0, 0, 224, 3, 80, "graphite"), box(0, 3, 8, 224, 5, 12, "steel"), box(0, 152, 8, 224, 156, 12, "steel"),
              box(0, 3, 12, 6, 160, 16, "gray"), box(218, 3, 12, 224, 160, 16, "gray")]
    for x in range(0, 225, 37):
        x0 = min(x, 220)
        solids += [box(x0, 3, z, x0 + 4, 150, z + 4, "gray") for z in (30, 72)]
    cells, lights = [], [[], [], []]
    for level in range(6):
        y = 10 + 23 * level
        solids += [box(0, y, 30, 224, y + 2, 76, "steel"), box(0, y + 17, 72, 224, y + 20, 78, "graphite")]
        for n in range(24):
            x = 6 + 9 * n
            cells.append(box(x, y + 2, 36, x + 6, y + 15, 68, "steel" if n % 4 else "graphite", up="copper"))
            lights[(n + level) % 3].append(box(x + 1, y + 2.6, 29.4, x + 5, y + 4.4, 30.2, "lamp_green" if (n + level) % 7 else "lamp_amber", glow=True))
    blink = [group(part, swell((112, 80, 30), curve(1.8, [(0, 1), (1.2, 1), (1.3, 0), (1.7, 0), (1.8, 1)], phase=.6 * k)), when=RUN) for k, part in enumerate(lights)]
    dark = group([box(6 + 9 * n, 12.6 + 23 * level, 29.6, 10 + 9 * n, 14.4 + 23 * level, 30.2, "graphite") for level in range(6) for n in range(24)])
    travel = slide((1, 0, 0), curve(12, [(0, 0), (2, 0), (5, 150), (7, 150), (10, 60), (12, 0)], ease=True))
    lift = slide((0, 1, 0), curve(12, [(0, 0), (2, 92), (5, 46), (7, 0), (10, 115), (12, 0)], ease=True))
    mast = group([box(20, 5, 6, 26, 152, 14, "lamp_amber"), box(34, 5, 6, 40, 152, 14, "lamp_amber"), box(16, 5, 4, 44, 14, 16, "graphite"),
                  box(16, 148, 4, 44, 156, 16, "graphite")], travel)
    tray = group([box(14, 16, 14, 46, 20, 28, "gray"), *[box(18 + 9 * n, 20, 16, 24 + 9 * n, 31, 27, "steel", up="copper") for n in range(3)]], lift, travel)
    return rig((14, 10, 5), group(solids), group(cells), dark, blink, mast, tray, lamp(214, 160, 14))


def pack_line():
    """A gantry picks cells off a belt and sets them into an open pack tray. 12 x 6 x 6."""
    solids = [
        box(0, 0, 0, 192, 3, 96, "graphite"),
        box(0, 3, 60, 192, 18, 82, "gray"), box(0, 18, 60, 192, 20, 62, "steel"), box(0, 18, 80, 192, 20, 82, "steel"),
        *cabinet(40, 3, 14, 112, 20, 52), *cabinet(128, 3, 14, 184, 20, 52),
        *[box(x, 3, z, x + 6, 84, z + 6, "white") for x in (20, 166) for z in (6, 84)],
        box(20, 84, 6, 172, 92, 12, "white"), box(20, 84, 84, 172, 92, 90, "white"), box(22, 92, 8, 170, 94, 10, "cyan", glow=True),
        *console(4, 30, 14), box(2, 3, 14, 18, 26, 24, "gray"),
    ]
    for x, full in ((76, 3), (156, 5)):
        solids += [box(x - 28, 20, 18, x + 28, 22, 48, "graphite"), box(x - 28, 22, 18, x - 26, 32, 48, "bright"), box(x + 26, 22, 18, x + 28, 32, 48, "bright"),
                   box(x - 28, 22, 18, x + 28, 32, 20, "bright"), box(x - 28, 22, 46, x + 28, 32, 48, "bright")]
        solids += [box(x - 24 + 10 * n, 22, 22, x - 16 + 10 * n, 32, 44, "steel", up="copper") for n in range(full)]
    belt = group([box(1, 20, 62, 191, 20.6, 80, "graphite")])
    cells = group([box(x, 20.6, 64, x + 8, 32, 78, "steel", up="copper") for x in range(4, 160, 24)], slide((1, 0, 0), curve(3, [(0, 0), (1.4, 0), (3, 24)])))
    reach = slide((0, 0, 1), curve(6, [(0, 38), (1, 38), (2.4, 0), (4, 0), (5.4, 38), (6, 38)], ease=True))
    along = slide((1, 0, 0), curve(6, [(0, 0), (1, 0), (2.4, 42), (4, 42), (5.4, 0), (6, 0)], ease=True))
    dip = slide((0, 1, 0), curve(6, [(0, 0), (.4, -26), (1, 0), (2.8, 0), (3.4, -24), (4, 0), (6, 0)], ease=True))
    bridge = group([box(54, 92, 6, 66, 96, 90, "lamp_amber")], along)
    head = group([box(52, 82, 26, 68, 90, 40, "graphite"), drum("y", (60, 0, 33), 2.4, (60, 82), "bright", sides=10),
                  box(54, 56, 27, 66, 60, 39, "gray"), box(56, 45, 28, 64, 56, 38, "steel", up="copper")], dip, along, reach)
    return rig((12, 6, 6), group(solids), belt, cells, bridge, head, lamp(186, 20, 20))


RIGS = {"battery_mixer": mixer, "battery_coater": coater, "battery_calender": calender, "battery_slitter": slitter,
        "battery_winder": winder, "battery_filler": filler, "battery_formation": formation, "battery_packer": pack_line}
BLOCKS = {
    "battery_mixer_t5": "battery_mixer", "battery_coater_t5": "battery_coater", "battery_calender_t5": "battery_calender",
    "battery_slitter_t5": "battery_slitter", "battery_winder_t5": "battery_winder", "battery_filler_t5": "battery_filler",
    "battery_formation_t5": "battery_formation", "battery_packer_t5": "battery_packer",
}
CELLS = "shape"
