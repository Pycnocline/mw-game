"""Work stations of the battery plant, one block to the metre: mixing tank, coating head, drying oven,
roll press, slitter, winder, filling glovebox, formation rack and pack station. The cabinets and the loading
table standing against them are shared by every plant (`pack_rigs_module`)."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, swell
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
    """One planetary mixer: paddles circling inside a tank under its powder hopper. 5 x 9 x 6."""
    c = (40, 0, 46)
    ring = lambda r, a, b, tex, **k: drum("y", c, r, (a, b), tex, sides=24, **k)
    solids = [
        box(0, 0, 0, 80, 4, 96, "graphite"),
        # tank on a skirt, with a collar and a lid
        ring(28, 4, 14, "gray", hollow=21), ring(27, 14, 66, "bright", hollow=24), ring(29, 24, 28, "steel_rivet", hollow=27),
        ring(29, 52, 56, "steel_rivet", hollow=27), ring(30, 66, 70, "steel_rivet", hollow=10),
        # drive head on two columns, hopper above
        box(2, 4, 40, 9, 122, 54, "white"), box(71, 4, 40, 78, 122, 54, "white"), box(2, 122, 32, 78, 136, 60, "white"),
        box(4, 136, 34, 76, 139, 58, "graphite"), box(2, 126, 31.4, 78, 129, 32, "cyan", glow=True),
        drum("y", c, 9, (98, 122), "steel", sides=16),
        drum("y", (20, 0, 22), 11, (100, 130), "bright", sides=20), drum("y", (20, 0, 22), 6, (88, 100), "steel", sides=16),
        drum("y", (20, 0, 22), 2.4, (70, 88), "steel", sides=10), box(18, 4, 8, 23, 104, 13, "gray"), box(18, 100, 13, 23, 104, 14, "gray"),
        drum("y", (68, 0, 84), 3.6, (4, 112), "copper", sides=10), box(40, 109, 82, 68, 115, 88, "copper"),
        *cabinet(48, 4, 4, 76, 44, 18), *console(56, 30, 4),
    ]
    port = group([drum("z", (40, 40, 0), 8, (15.5, 19), "steel", hollow=5.8, sides=16), drum("z", (40, 40, 0), 5.8, (17, 18.4), "violet", sides=16, glow=True)])
    arm = group([box(26, 82, 43, 54, 88, 49, "steel"), drum("y", (30, 0, 46), 2, (18, 82), "bright", sides=8), drum("y", (50, 0, 46), 2, (18, 82), "bright", sides=8),
                 box(24, 18, 44, 36, 30, 48, "bright"), box(44, 18, 44, 56, 30, 48, "bright")], spin("y", c, 3), when=RUN)
    shaft = group([drum("y", c, 5, (80, 98), "bright", sides=12)])
    dust = puffs((20, 90, 34), 8, 3, 3, 2, "puff", (1, 1))
    motor = group([drum("y", (56, 0, 46), 8, (139, 144), "graphite", "cyan", sides=12)], spin("y", (56, 0, 46), 1.5), when=RUN)
    return rig((5, 9, 6), group(solids), port, shaft, arm, motor, dust, lamp(8, 138, 40))


def coater():
    """The coating head: foil unwinds, takes its slurry on the backing roll and winds up wet. 8 x 8 x 6."""
    solids = [
        box(0, 0, 0, 128, 3, 96, "graphite"),
        box(40, 3, 12, 88, 34, 84, "white"), box(48, 34, 18, 80, 40, 78, "steel"), box(56, 62, 16, 72, 74, 80, "bright"),
        box(60, 52, 20, 68, 62, 76, "violet"), box(46, 3, 80, 52, 112, 86, "gray"), box(76, 3, 80, 82, 112, 86, "gray"),
        box(46, 112, 16, 82, 120, 86, "white"), box(48, 120, 30, 80, 123, 72, "graphite"),
        drum("y", (64, 0, 90), 4, (3, 74), "copper", sides=10), box(62, 72, 76, 66, 76, 92, "copper"),
        drum("y", (64, 0, 48), 12, (80, 104), "bright", sides=16), drum("y", (64, 0, 48), 3, (104, 112), "steel", sides=10),
        *cabinet(42, 3, 4, 86, 30, 12), *console(54, 22, 4),
    ]
    rolls = []
    for x, r, t in ((18, 16, "coil_across"), (110, 16, "graphite")):
        rolls += roll(x, 30, 20, 76, r, t)
        solids += [*stand(x, 30, 8, 8), *stand(x, 30, 80, 8)]
    web = group([box(18, 46, 20, 64, 46.8, 76, "bright"), box(64, 46, 22, 110, 46.8, 74, "graphite")])
    return rig((8, 8, 6), group(solids), web, rolls, lamp(52, 122, 36))


def dryer():
    """One drying oven: wet coil goes in at one end, comes out dry at the other. 6 x 6 x 6."""
    solids = [
        box(0, 0, 0, 96, 3, 96, "graphite"),
        box(16, 3, 14, 80, 26, 82, "gray"), box(16, 56, 14, 80, 80, 82, "white"), box(16, 26, 76, 80, 56, 82, "white"),
        box(16, 26, 14, 19, 56, 76, "white"), box(77, 26, 14, 80, 56, 76, "white"), box(18, 80, 16, 78, 84, 80, "graphite"),
        box(16, 58, 13.4, 80, 60, 14.2, "cyan", glow=True), box(47, 26, 14, 49, 56, 16, "steel"),
        box(22, 64, 13.4, 42, 76, 14.2, "vent_white"), box(54, 64, 13.4, 74, 76, 14.2, "vent_white"),
        box(28, 8, 13.4, 40, 18, 14.2, "vent_white"), box(56, 8, 13.4, 68, 18, 14.2, "vent_white"),
        drum("y", (48, 0, 48), 11, (84, 92), "bright", sides=16), drum("y", (48, 0, 48), 14, (92, 96), "graphite", sides=16),
    ]
    rolls = []
    for x, t in ((8, "graphite"), (88, "graphite")):
        rolls += roll(x, 40, 26, 70, 7.6, t, "steel", 1.4)
        solids += [*stand(x, 40, 18, 6), *stand(x, 40, 72, 6)]
    web = group([box(8, 46.4, 28, 88, 47.2, 68, "graphite")])
    glow = group([box(24 + 24 * k, 52, 18, 40 + 24 * k, 55, 74, "hot", glow=True) for k in range(3) if k != 1], when=RUN)
    return rig((6, 6, 6), group(solids), web, rolls, glow, puffs((48, 96, 48), 1, 3, 3, 4, "puff", (6, 0)), lamp(20, 84, 20))


def calender():
    """Two great polished rolls squeeze the coated foil between tall frames. 5 x 7 x 6."""
    solids = [
        box(0, 0, 0, 80, 4, 96, "graphite"),
        *[s for z in (14, 72) for s in (box(22, 4, z, 58, 100, z + 10, "green_rivet"), box(26, 100, z + 1, 54, 108, z + 9, "graphite"),
                                        drum("y", (40, 0, z + 5), 6, (108, 112), "steel", sides=12))],
        box(28, 92, 24, 52, 100, 72, "steel"),
        *cabinet(56, 4, 4, 78, 40, 14), *console(61, 28, 4),
    ]
    rolls = roll(40, 32, 24, 72, 16, "bright", "steel", 1.6) + roll(40, 66, 24, 72, 16, "bright", "steel", 1.6, back=True)
    for x in (8, 72):
        solids += [*stand(x, 48, 18, 6), *stand(x, 48, 72, 6)]
        rolls += roll(x, 48, 28, 68, 8, "graphite", "steel", 1.2)
    web = group([box(8, 48.6, 30, 72, 49.2, 66, "graphite")])
    hit = puffs((40, 50, 28), 8, 2, 1.2, 1, "spark", (6, 0))
    return rig((5, 7, 6), group(solids), web, rolls, hit, lamp(70, 40, 8))


def slitter():
    """Spinning knives part one web into strips that wind up side by side. 4 x 5 x 5."""
    solids = [
        box(0, 0, 0, 64, 4, 80, "graphite"),
        *cabinet(20, 4, 12, 44, 28, 68), box(22, 28, 10, 42, 64, 14, "white"), box(22, 28, 66, 42, 64, 70, "white"),
        box(22, 64, 10, 42, 72, 70, "white"), box(24, 72, 12, 40, 80, 68, "graphite"), box(22, 66, 9.4, 42, 68, 10.2, "cyan", glow=True),
        *console(46, 22, 12), box(45, 4, 12, 58, 18, 18, "gray"),
    ]
    for x in (9, 55):
        solids += [*stand(x, 30, 14, 6), *stand(x, 30, 62, 6)]
    supply = roll(9, 30, 22, 60, 9, "graphite", "steel", 1.4)
    wound = [r for n in range(4) for r in roll(55, 30, 21 + 10 * n, 29 + 10 * n, 8, "graphite", "copper", 1.1)]
    web = group([box(9, 38, 22, 32, 38.6, 60, "graphite"), *[box(32, 37.2, 22 + 10 * n, 55, 37.8, 29 + 10 * n, "graphite") for n in range(4)]])
    knives = [group([drum("z", (32, y, 0), 6, (z, z + 1), "bright", sides=16), box(26, y - .5, z - .2, 38, y + .5, z + 1.2, "steel")],
                    spin("z", (32, y, z), .5), when=RUN) for y in (32, 45) for z in (20.5, 30.5, 40.5, 50.5, 59.5)]
    return rig((4, 5, 5), group(solids), web, supply, wound, knives, lamp(28, 72, 20))


def winder():
    """A turret of mandrels winds two electrodes and a separator into tight cores. 4 x 5 x 4."""
    c = (42, 34, 0)
    solids = [
        box(0, 0, 0, 64, 4, 64, "graphite"), *cabinet(2, 4, 34, 62, 22, 60), box(2, 22, 50, 62, 72, 60, "white"), box(4, 72, 48, 60, 76, 62, "graphite"),
        box(2, 68, 49.4, 62, 70, 50.2, "cyan", glow=True), box(4, 76, 52, 30, 80, 58, "steel"),
        *console(44, 10, 8), box(46, 4, 8, 54, 6, 34, "steel"),
    ]
    rolls = []
    for x, y, t in ((9, 58, "coil_across"), (9, 34, "graphite"), (20, 66, "bright")):
        rolls += roll(x, y, 30, 50, 7.6, t, "steel", 1.3)
    webs = group([box(9, 50.6, 34, 34, 51.2, 46, "coil_across"), box(9, 24.6, 34, 34, 25.2, 46, "graphite"), box(20, 56.6, 34, 34, 57.2, 46, "bright")])
    turret = group([drum("z", c, 17, (46, 50), "steel", sides=24),
                    *[drum("z", (42 + 10 * math.cos(a), 34 + 10 * math.sin(a), 0), 5, (32, 46), "coil_across", "copper", sides=14) for a in (math.tau * k / 3 for k in range(3))]],
                   spin("z", (42, 34, 48), 6), when=RUN)
    rest = group([drum("z", c, 17, (46, 50), "steel", sides=24)], when=["idle", "fault"])
    tray = group([drum("y", (9 + 12 * n, 0, 18), 4.6, (4, 16), "coil_across", "bright", sides=14) for n in range(3)])
    return rig((4, 5, 4), group(solids), rolls, webs, turret, rest, tray, lamp(8, 76, 40))


def filler():
    """A sealed glovebox where needles dose the electrolyte into a row of cans. 5 x 6 x 5."""
    solids = [
        box(0, 0, 0, 80, 3, 80, "graphite"), *cabinet(3, 3, 12, 77, 24, 68),
        box(3, 24, 62, 77, 72, 68, "white"), box(3, 24, 12, 8, 72, 62, "white"), box(72, 24, 12, 77, 72, 62, "white"), box(3, 72, 12, 77, 80, 68, "white"),
        box(8, 72, 11.4, 72, 74, 12.2, "cyan", glow=True), box(16, 70, 30, 64, 72, 40, "light", glow=True),
        *[box(x - .8, 24, 12, x + .8, 72, 13.6, "steel") for x in (8, 40, 72)],
        box(8, 44, 12, 72, 45.6, 13.4, "steel"), box(8, 24, 30, 72, 26, 46, "steel"),
        drum("y", (60, 0, 56), 9, (80, 96), "bright", sides=16), drum("y", (20, 0, 56), 6, (80, 96), "steel", sides=12),
        drum("x", (0, 90, 56), 3, (20, 60), "copper", sides=10), *console(56, 14, 12),
    ]
    ports = [drum("z", (x, 36, 0), 5, (9, 12.4), "graphite", hollow=3.4, sides=14) for x in (24, 56)]
    step = curve(4, [(0, 0), (2.4, 0), (4, 16)])
    cans = group([box(x, 26, 34, x + 8, 40, 42, "bright", up="copper") for x in range(10, 52, 16)], slide((1, 0, 0), step))
    plunge = slide((0, 1, 0), curve(4, [(0, 0), (.8, -8), (1.8, -8), (2.4, 0), (4, 0)], ease=True))
    needles = group([box(12, 56, 34, 58, 60, 42, "graphite"), *[drum("y", (x + 4, 0, 38), 1, (46, 56), "bright", sides=8) for x in range(10, 58, 16)]], plunge)
    fluid = group([drum("y", (x + 4, 0, 38), .6, (40, 46), "cyan", sides=6, glow=True) for x in range(10, 58, 16)], swell((34, 42, 38), curve(4, [(0, 0), (.8, 0), (1, 1), (1.7, 1), (1.9, 0), (4, 0)])), when=RUN)
    return rig((5, 6, 5), group(solids), group(ports), cans, needles, fluid, lamp(70, 80, 20))


def formation():
    """One rack of cells charging and discharging, their lamps chasing, a stacker crane in front. 4 x 10 x 5."""
    solids = [box(0, 0, 0, 64, 3, 80, "graphite"), box(2, 3, 8, 62, 5, 12, "steel"), box(2, 152, 8, 62, 156, 12, "steel"),
              box(2, 3, 12, 5, 160, 16, "gray"), box(59, 3, 12, 62, 160, 16, "gray"), box(2, 150, 28, 62, 158, 76, "graphite")]
    solids += [box(x, 3, z, x + 3, 150, z + 4, "gray") for x in (1, 60) for z in (30, 72)]
    cells, lights = [], [[], [], []]
    for level in range(6):
        y = 10 + 23 * level
        solids += [box(1, y, 30, 63, y + 2, 76, "steel"), box(1, y + 17, 72, 63, y + 20, 78, "graphite")]
        for n in range(6):
            x = 6 + 9 * n
            cells.append(box(x, y + 2, 36, x + 6, y + 15, 68, "steel" if n % 4 else "graphite", up="copper"))
            lights[(n + level) % 3].append(box(x + 1, y + 2.6, 29.4, x + 5, y + 4.4, 30.2, "lamp_green" if (n + level) % 7 else "lamp_amber", glow=True))
    blink = [group(part, swell((32, 80, 30), curve(1.8, [(0, 1), (1.2, 1), (1.3, 0), (1.7, 0), (1.8, 1)], phase=.6 * k)), when=RUN) for k, part in enumerate(lights)]
    dark = group([box(6 + 9 * n, 12.6 + 23 * level, 29.6, 10 + 9 * n, 14.4 + 23 * level, 30.2, "graphite") for level in range(6) for n in range(6)])
    travel = slide((1, 0, 0), curve(12, [(0, 0), (2, 0), (5, 30), (7, 30), (10, 12), (12, 0)], ease=True))
    lift = slide((0, 1, 0), curve(12, [(0, 0), (2, 92), (5, 46), (7, 0), (10, 115), (12, 0)], ease=True))
    mast = group([box(12, 5, 8, 15, 152, 11, "lamp_amber"), box(8, 5, 6, 19, 12, 16, "graphite"),
                  box(8, 148, 6, 19, 156, 16, "graphite")], travel)
    tray = group([box(5, 16, 14, 25, 20, 28, "gray"), *[box(7 + 9 * n, 20, 16, 13 + 9 * n, 31, 27, "steel", up="copper") for n in range(2)]], lift, travel)
    return rig((4, 10, 5), group(solids), group(cells), dark, blink, mast, tray, lamp(56, 160, 14))


def pack_line():
    """A gantry picks cells off a belt and sets them into an open pack tray. 6 x 6 x 6."""
    solids = [
        box(0, 0, 0, 96, 3, 96, "graphite"),
        box(0, 3, 60, 96, 18, 82, "gray"), box(0, 18, 60, 96, 20, 62, "steel"), box(0, 18, 80, 96, 20, 82, "steel"),
        *cabinet(20, 3, 14, 76, 20, 52),
        *[box(x, 3, z, x + 6, 84, z + 6, "white") for x in (6, 84) for z in (6, 84)],
        box(6, 84, 6, 90, 92, 12, "white"), box(6, 84, 84, 90, 92, 90, "white"), box(8, 92, 8, 88, 94, 10, "cyan", glow=True),
        *console(78, 30, 14), box(76, 3, 14, 92, 26, 24, "gray"),
    ]
    solids += [box(20, 20, 18, 76, 22, 48, "graphite"), box(20, 22, 18, 22, 32, 48, "bright"), box(74, 22, 18, 76, 32, 48, "bright"),
               box(20, 22, 18, 76, 32, 20, "bright"), box(20, 22, 46, 76, 32, 48, "bright")]
    solids += [box(24 + 10 * n, 22, 22, 32 + 10 * n, 32, 44, "steel", up="copper") for n in range(3)]
    belt = group([box(1, 20, 62, 95, 20.6, 80, "graphite")])
    cells = group([box(x, 20.6, 64, x + 8, 32, 78, "steel", up="copper") for x in range(4, 70, 24)], slide((1, 0, 0), curve(3, [(0, 0), (1.4, 0), (3, 24)])))
    reach = slide((0, 0, 1), curve(6, [(0, 38), (1, 38), (2.4, 0), (4, 0), (5.4, 38), (6, 38)], ease=True))
    along = slide((1, 0, 0), curve(6, [(0, 0), (1, 0), (2.4, 24), (4, 24), (5.4, 0), (6, 0)], ease=True))
    dip = slide((0, 1, 0), curve(6, [(0, 0), (.4, -26), (1, 0), (2.8, 0), (3.4, -24), (4, 0), (6, 0)], ease=True))
    bridge = group([box(30, 92, 6, 42, 96, 90, "lamp_amber")], along)
    head = group([box(28, 82, 26, 44, 90, 40, "graphite"), drum("y", (36, 0, 33), 2.4, (60, 82), "bright", sides=10),
                  box(30, 56, 27, 42, 60, 39, "gray"), box(32, 45, 28, 40, 56, 38, "steel", up="copper")], dip, along, reach)
    return rig((6, 6, 6), group(solids), belt, cells, bridge, head, lamp(90, 20, 20))


RIGS = {"battery_mixer": mixer, "battery_coater": coater, "battery_dryer": dryer, "battery_calender": calender, "battery_slitter": slitter,
        "battery_winder": winder, "battery_filler": filler, "battery_formation": formation, "battery_packer": pack_line}
BLOCKS = {
    "battery_mixer_t5": "battery_mixer", "battery_coater_t5": "battery_coater", "battery_dryer_t5": "battery_dryer", "battery_calender_t5": "battery_calender",
    "battery_slitter_t5": "battery_slitter", "battery_winder_t5": "battery_winder", "battery_filler_t5": "battery_filler",
    "battery_formation_t5": "battery_formation", "battery_packer_t5": "battery_packer",
}
CELLS = "shape"
