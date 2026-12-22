"""One job through the ages: flattening metal, from a hand hammer to a powered rolling mill.

Early ages fit one block. From steam on the machine outgrows it; the later ones are in
`pack_rigs_vast.py`."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, sparks, spin, swing, wheel

BEAT, HIT = 2.0, 1.0


def drop(depth, period=BEAT, hit=HIT, rise=.8):
    """Lift slowly, hang, fall fast and rest on the work."""
    return curve(period, [(0, 0), (hit - .16, 0), (hit, depth), (hit + .15, depth), (hit + .15 + rise, 0), (period, 0)])


def work(at, wide, travel, thick, thin, period=BEAT, hit=HIT, hot="hot", cold="bright"):
    """A billet slides in from the east, is flattened on the hit and leaves west as a plate."""
    x, y, z = at
    ride = slide((1, 0, 0), curve(period, [(0, travel), (hit * .6, 0), (hit * 1.45, 0), (period, -travel)], ease=True))
    billet = box(x - wide, y, z - wide, x + wide, y + thick, z + wide, hot, glow=True)
    plate = box(x - wide * 1.7, y, z - wide * 1.4, x + wide * 1.7, y + thin, z + wide * 1.4, cold)
    return [group([billet], shown(at, period, hit * .2, hit), ride, when=["run"]),
            group([plate], shown(at, period, hit, period * .92), ride, when=["run"])]


def bronze():
    """A hand hammer on a stone anvil."""
    pivot = (8, 11.5, 15)
    still = group([
        drum("y", (8, 0, 7), 5.6, (0, 6.5), "darkwood", "timber", sides=10), drum("y", (8, 0, 7), 5.9, (4.4, 5.4), "bronze", sides=10),
        box(3.5, 6.5, 3, 12.5, 9.4, 11, "stone"), box(5, 9.4, 4.4, 11, 9.9, 9.6, "bronze"),
        box(1.2, 0, 12.6, 3, 7, 14.4, "timber", turn=("z", 6, (2, 0, 13))), box(6.6, 0, 14.2, 9.4, 12.6, 15.8, "timber"),
        box(12.6, 0, 11.6, 15.6, 4, 15, "leather"), box(13, 4, 12, 15.2, 5, 14.6, "bronze"),
    ])
    hammer = group([box(7.4, 11, 5.4, 8.6, 12.2, 15.4, "timber"), box(6, 10.2, 4.4, 10, 13, 7.4, "bronze"),
                    box(6.3, 9.9, 4.7, 9.7, 10.2, 7.1, "brass")],
                   swing("x", pivot, curve(BEAT, [(0, 34), (.8, 40), (HIT, 0), (1.15, 1), (1.3, 8), (BEAT, 34)])))
    return rig((1, 1, 1), still, hammer, work((8, 9.9, 6.6), 1.4, 7, 1.2, .5), sparks((8, 10.4, 6), BEAT, HIT, 4, count=5))


def iron():
    """A water-driven drop hammer: the cam lifts the weight and lets go."""
    still = group([
        box(0, 0, 0, 16, 2, 16, "stone"), box(3.5, 2, 3, 12.5, 4.6, 11, "cast_rivet"), box(4.5, 4.6, 4, 11.5, 5, 10, "steel"),
        box(.5, 2, 5.4, 2.8, 16, 8.8, "timber"), box(13.2, 2, 5.4, 15.5, 16, 8.8, "timber"), box(0, 14, 5, 16, 16, 9.2, "darkwood"),
        *[box(x, y, 5.1, x + 3, y + 1, 9.1, "cast_rivet") for x in (.1, 12.9) for y in (4, 11.6)],
        box(.8, 2, 11.6, 2.4, 10.4, 13.6, "timber"), box(13.6, 2, 11.6, 15.2, 10.4, 13.6, "timber"),
    ])
    shaft = group([drum("x", (0, 10.4, 12.6), .9, (-.4, 16.4), "steel", sides=8), *gear("x", (0, 10.4, 12.6), 2, (3.4, 5), "cast", 6),
                   box(7, 9.4, 11.6, 9, 14.2, 13.6, "cast"), drum("x", (0, 10.4, 12.6), 1.8, (6.6, 9.4), "cast", sides=8)],
                  spin("x", (0, 10.4, 12.6), BEAT, 40))
    weight = group([box(4, 9.4, 4.4, 12, 13, 9.4, "cast_rivet"), box(3.7, 10.6, 4.1, 12.3, 11.6, 9.7, "steel"),
                    box(5, 8.4, 5, 11, 9.4, 8.8, "steel"), box(7.2, 12.2, 9.4, 8.8, 13.4, 11.4, "steel")], slide((0, -1, 0), drop(2.4)))
    return rig((1, 1, 1), still, shaft, weight, work((8, 5, 7), 1.6, 9, 2, .8), sparks((8, 5.6, 6), BEAT, HIT, 5))


def water_wheel():
    """The mill wheel that turns the iron-age hammer: its axle meets the cam shaft of a
    hammer standing one block up and one block further south. 1 x 3 x 3."""
    y, z = 26.4, 28.6
    at = (0, y, z)
    rim = [drum("x", at, 18, (x, x + 1.6), "timber", hollow=15, sides=20) for x in (2.6, 11.8)]
    paddles = [box(2.6, y + 12, z - .6, 13.4, y + 19.2, z + .6, "darkwood", turn=("x", 30 * k, at)) for k in range(12)]
    arms = [box(x, y, z - .8, x + 1.2, y + 15.4, z + .8, "timber", turn=("x", 60 * k, at)) for x in (2.8, 12) for k in range(6)]
    hub = [drum("x", at, 3, (2, 14), "darkwood", "timber", sides=10), drum("x", at, 1.3, (-1, 16.4), "cast", sides=8)]
    still = group([box(x, 0, z - 3, x + 1.6, y - 1.4, z + 3, "stone") for x in (0, 14.4)] + [box(x - .2, y - 1.4, z - 2.4, x + 1.8, y + 1.6, z + 2.4, "cast_rivet") for x in (0, 14.4)])
    return rig((1, 3, 3), still, group(rim + paddles + arms + hub, spin("x", at, BEAT * 3)))


def steam():
    """A steam hammer astride its anvil: two bowed legs, a cylinder up top. 3 x 4 x 2."""
    x, z = 24, 16
    legs = []
    for side in (-1, 1):
        for y0, y1, off, lean in ((0, 15, 19, -4), (14, 28, 18, -14), (27, 39, 14.5, -26)):
            cx = x + side * off
            legs.append(box(cx - 3.4, y0, z - 6, cx + 3.4, y1, z + 6, "green_rivet", turn=("z", -side * lean, (cx, y0, z))))
            legs.append(box(cx - 1, y0 + 2, z - 6.6, cx + 1, y1 - 1, z + 6.6, "cast", turn=("z", -side * lean, (cx, y0, z))))
        legs.append(box(x + side * 19 - 4.8, 0, z - 8, x + side * 19 + 4.8, 3, z + 8, "cast_rivet"))
    still = group([
        *legs, box(0, 0, 4, 48, 1.4, 28, "stone"),
        box(12, 1.4, 6, 36, 5, 26, "cast_rivet"), box(15, 5, 9, 33, 8.6, 23, "cast"), box(17, 8.6, 11, 31, 10, 21, "bright"),
        # crown, guides and cylinder
        box(11, 37, 8, 37, 44, 24, "green_rivet"), box(10, 38.6, 7.4, 38, 40, 24.6, "brass"),
        box(14.6, 21, 13.4, 16.4, 38, 18.6, "bright"), box(31.6, 21, 13.4, 33.4, 38, 18.6, "bright"),
        drum("y", (x, 0, z), 7, (44, 60), "red", "cast", sides=16), *[drum("y", (x, 0, z), 7.6, (y, y + 1.6), "brass", sides=16) for y in (44, 51.4, 58.6)],
        drum("y", (x, 0, z), 4, (60.2, 62), "cast_rivet", sides=12), drum("y", (x, 0, z), 1.4, (62, 63.6), "brass", sides=8),
        # valve chest, steam pipe down the back, gauge
        box(31, 46, 12.6, 35, 57, 19.4, "cast_rivet"), drum("y", (38.6, 0, 22), 1.4, (3, 52), "copper", sides=8), drum("x", (0, 52, 22), 1.4, (30, 39.8), "copper", sides=8),
        *[drum("y", (38.6, 0, 22), 1.9, (y, y + 1.4), "brass", sides=8) for y in (12, 28, 44)],
        drum("z", (24, 41.2, 0), 2.6, (6.6, 7.6), "brass", "gauge", sides=12), box(3, 3, 25, 8, 5, 29, "brass"),
    ])
    ram = group([drum("y", (x, 0, z), 1.7, (32, 57), "bright", sides=10), box(16.6, 23, 10.4, 31.4, 32, 21.6, "cast_rivet"),
                 box(17.6, 26, 9.9, 30.4, 29, 22.1, "red"), box(18, 19.6, 11.6, 30, 23, 20.4, "bright")], slide((0, -1, 0), drop(8.2, rise=.7)))
    rod = group([drum("y", (33, 0, 16), .8, (42, 47), "bright", sides=8), box(32, 41, 15, 34, 43, 17, "brass")],
                slide((0, 1, 0), curve(BEAT, [(0, 0), (.7, 0), (.84, 2.6), (1.2, 2.6), (1.4, 0), (BEAT, 0)])))
    lever = group([box(5, 5, 26.4, 6, 14, 27.4, "steel"), box(4.6, 13.4, 26, 6.4, 16, 27.8, "red")],
                  swing("x", (5.5, 5, 27), curve(BEAT, [(0, 14), (.7, 14), (.9, -16), (1.2, -16), (1.5, 14), (BEAT, 14)], ease=True)))
    vent = puffs((31, 58, 16), 20, 6, BEAT, 3, "puff", (12, 4))
    return rig((3, 4, 2), still, ram, rod, lever, vent, work((x, 10, z), 3.2, 24, 4.6, 1.6), sparks((x, 11.4, z - 4), BEAT, HIT, 15, count=12, up=6),
               lamp(44, 1.4, 6))


def electric():
    """A rolling mill: motor, gearbox, four stacked rolls and a powered table. 3 x 3 x 2."""
    cx, cz, top = 24, 13, 18.5  # rolls run along z, metal along x
    still = group([
        box(0, 0, 1, 48, 3, 31, "cast_rivet"), box(0, 3, 1, 48, 3.5, 1.8, "hazard"),
        *[box(17, 3, z, 31, 8, z + 4, "green_rivet") for z in (3, 19)], *[box(17, 36, z, 31, 42, z + 4, "green_rivet") for z in (3, 19)],
        *[box(x, 8, z, x + 3.6, 36, z + 4, "green") for x in (17, 27.4) for z in (3, 19)],
        box(16, 42, 2, 32, 44, 24, "cast"), *[drum("y", (cx, 0, z + 2), 2.4, (44, 46.4), "brass", sides=8) for z in (3, 19)],
        *[box(21, y, z, 27, y + 5, z + 4.4, "brass") for y in (11.6, 27) for z in (2.8, 18.8)],
        # tables either side
        *[box(x, 12, z, x + 16, 16, z + 1.6, "green_rivet") for x in (.5, 31.5) for z in (5, 19.6)],
        *[box(x, 3, z, x + 2, 12, z + 1.6, "cast") for x in (2, 12.6, 33.4, 44) for z in (5, 19.6)],
        # motor and gearbox behind the stand
        box(18, 3, 24.6, 30, 28, 30, "cast_rivet"), box(33, 3, 23.4, 46, 5, 31, "cast"),
        drum("x", (0, 10.6, 27.2), 5, (33, 45), "vent", "cast_rivet", sides=14), box(36, 14, 25, 42, 17.4, 29.6, "green"),
        drum("x", (0, 10.6, 27.2), 5.4, (32.4, 34), "red", sides=14), drum("x", (0, 10.6, 27.2), 5.4, (44, 45.6), "red", sides=14),
        box(2, 3, 25, 14, 26, 30, "gray"), box(3, 14, 24.6, 9, 22, 25, "screen", glow=True), box(10, 6, 24.7, 13, 24, 25, "vent"),
        drum("y", (39, 0, 27.4), 1, (17.4, 21), "copper", sides=8), drum("x", (0, 21, 27.4), 1, (12, 40), "copper", sides=8),
    ])
    rolls = []
    for y, r, turn, tex in ((13.6, 3.4, 1.5, "steel"), (22.6, 3.4, -1.5, "steel"), (7.4, 3, -1.3, "cast"), (30, 4.2, 1.8, "cast")):
        at = (cx, y, 0)
        rolls.append(group([drum("z", at, r, (7, 19), "bright" if tex == "steel" else "steel", tex, sides=16), drum("z", at, r * .55, (2.2, 25), tex, "brass", sides=10),
                            box(cx - .5, y + r - .3, 7.2, cx + .5, y + r + .1, 18.8, "graphite")], spin("z", at, turn * r / 3.4)))
    for x in (3.5, 8, 12.5, 35, 39.5, 44):
        at = (x, 15.4, 0)
        rolls.append(group([drum("z", at, 1.5, (6.6, 19.6), "steel", "graphite", sides=8), box(x - .2, 16.7, 7, x + .2, 17, 19, "graphite")], spin("z", at, .8)))
    pas = 4.0  # a slab goes through every four seconds, stretching as it leaves
    slab = lambda x0, x1, h, tex: box(x0, 17, 9, x1, 17 + h, 17, tex, glow=True)
    go = lambda a, b, t0, t1: slide((1, 0, 0), curve(pas, [(0, a), (t0, a), (t1, b), (pas, b)]))
    bars = [group([slab(0, 12, 3.6, "hot")], shown((6, 17, 13), pas, .2, 1.5), go(-2, 12, .2, 1.6), when=["run"]),
            group([slab(24, 44, 1.8, "dull")], shown((34, 17, 13), pas, 1.7, 3.3), go(0, 6, 1.7, 3.3), when=["run"])]
    screws = [group([drum("y", (cx, 0, z + 2), 1.2, (46.4, 49), "bright", sides=8), box(cx - 3, 48, z + 1.3, cx + 3, 49.4, z + 2.7, "red")],
                    swing("y", (cx, 0, z + 2), curve(pas, [(0, 0), (.6, 90), (1.6, 90), (2.4, 0), (pas, 0)], ease=True))) for z in (3, 19)]
    return rig((3, 3, 2), still, rolls, bars, screws, lamp(6, 26, 27))


RIGS = {"plate_bronze": bronze, "plate_iron": iron, "plate_wheel": water_wheel, "plate_steam": steam, "plate_electric": electric}
BLOCKS = {"press": "plate_bronze", "press_t2": "plate_iron", "press_t3": "plate_steam", "press_t4": "plate_electric"}
GAPS = {"plate_steam": [(0, 3, 0), (0, 3, 1)], "plate_electric": [(0, 2, 0), (2, 2, 0), (0, 2, 1), (2, 2, 1)]}
