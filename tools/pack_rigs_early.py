"""The first machines a player builds: the windmill, the assembly benches and the alloy furnaces."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, sparks, spin, swell, swing, wheel


def windmill():
    """A post mill: four canvas sails on a timber post, turning a shaft at the foot. 3 x 5 x 1.

    The sails stay above the second block, so people and machines fit against the post."""
    cx, hub = 24, 56
    lean = lambda x, z, axis, deg: box(x - .8, 4, z - .8, x + .8, 33, z + .8, "timber", turn=(axis, deg, (x, 4, z)))
    still = group([
        box(16, 0, 1, 32, 3, 16, "stone"), box(17.4, 3, 3.4, 30.6, 4.6, 15, "stone"),
        # the post and its four rakers
        drum("y", (cx, 0, 10), 2.6, (4, 50), "darkwood", sides=8),
        lean(18, 10, "z", -9), lean(30, 10, "z", 9), lean(cx, 14.4, "x", -6),
        *[drum("y", (cx, 0, 10), 3.1, (y, y + 1.4), "bronze", sides=8) for y in (12.4, 33, 47.4)],
        # gear box at the foot
        box(20, 4.6, 5.4, 28, 11.6, 14.6, "timber"), box(19.6, 11.2, 5, 28.4, 12.2, 15, "darkwood"),
        *[box(x, 6, 7.6, x + 1, 10.6, 12.4, "bronze") for x in (19.2, 27.8)],
        # mill house and pitched roof
        box(17.6, 49.4, 5, 30.4, 50.8, 16, "darkwood"), box(18.4, 50.8, 5.6, 29.6, 61, 15.6, "timber"),
        *[box(x, 50.8, 5.3, x + 1.2, 61, 15.8, "darkwood") for x in (18, 28.8)],
        box(22.2, 52, 15.5, 25.8, 58.4, 15.9, "darkwood"),
        box(23.2, 66.2, 4.6, 33.4, 67.6, 16, "leather", turn=("z", -38, (24, 67, 10))),
        box(14.6, 66.2, 4.6, 24.8, 67.6, 16, "leather", turn=("z", 38, (24, 67, 10))),
        box(21, 61, 6, 27, 64.4, 15.4, "timber"), box(23, 66.4, 4.2, 25, 68, 16, "darkwood"),
        box(21, 53, 4.6, 27, 59, 5.6, "bronze"),
    ])
    at = (cx, hub, 0)
    arms = [drum("z", at, 3.2, (.2, 3.4), "darkwood", "bronze", sides=8), drum("z", at, 1.4, (0, 6), "bronze", sides=8)]
    for k in range(4):
        turn = ("z", 90 * k + 10, at)
        arms += [box(cx - .9, hub + 2, 1.4, cx + .9, hub + 22.6, 2.8, "timber", turn=turn),
                 box(cx + .9, hub + 6, 1.9, cx + 6.6, hub + 22, 2.4, "canvas", turn=turn),
                 box(cx + 6.4, hub + 5.6, 1.6, cx + 7.2, hub + 22.4, 2.7, "timber", turn=turn),
                 *[box(cx - 1.6, hub + y, 1.5, cx + 7, hub + y + .7, 2.7, "darkwood", turn=turn) for y in (5.6, 11, 16.4, 21.8)]]
    sails = group(arms, spin("z", at, 5.6))
    post = (cx, 0, 5.4)
    upright = group([drum("y", post, .9, (11.6, 50), "bronze", sides=6), box(cx - 1.3, 28, 4.7, cx + 1.3, 29, 6.1, "brass"),
                     *gear("y", post, 2, (13.2, 14.6), "bronze", 6, tooth=.9)], spin("y", post, 2.8))
    axle = (0, 8.3, 10)
    take_off = group([drum("x", axle, 1.1, (16, 32), "cast", sides=8), *gear("x", axle, 2.4, (16.6, 18.2), "bronze", 8, tooth=.9),
                      *gear("x", axle, 2.4, (29.8, 31.4), "bronze", 8, tooth=.9)], spin("x", axle, 2.8))
    return rig((3, 5, 1), still, sails, upright, take_off)


def _bench(frame, metal, top, driven):
    """An indexing bench: a round table carries four jobs under a cam-driven punch."""
    beat = 2.0
    still = group([
        *[box(x, 0, z, x + 2, 7, z + 2, frame) for x in (.6, 13.4) for z in (1, 13)],
        box(.8, 2, 2, 15.2, 3, 14.6, frame), box(0, 7, .4, 16, 8.6, 16, top), box(-.1, 7.4, .2, 16.1, 8.2, .6, metal),
        # parts bins under the bench
        box(2.6, 3, 3, 7.4, 5.4, 9, "leather"), box(3.2, 5.2, 3.6, 6.8, 5.8, 8.4, "ore"), box(8.6, 3, 3, 13.4, 5.4, 9, "leather"), box(9.2, 5.2, 3.6, 12.8, 5.8, 8.4, "copper"),
        # gallows frame over the table
        box(1.6, 8.6, 11.6, 3.4, 17.6, 14.2, frame), box(12.6, 8.6, 11.6, 14.4, 17.6, 14.2, frame), box(1, 16.4, 11.2, 15, 18.4, 14.6, frame),
        box(6.6, 11, 9.4, 9.4, 17.6, 11.6, metal), box(6.2, 15, 9, 9.8, 16, 14.2, "brass"),
        # tool board and vice
        box(3.4, 9, 14.2, 12.6, 16.4, 15, "darkwood"), box(4.4, 10, 13.8, 5.2, 15, 14.3, "bright"), box(10.6, 10.6, 13.8, 11.6, 15.4, 14.3, "steel"),
        box(.4, 8.6, 1.4, 3, 11, 4.4, metal), box(.8, 11, 1, 2.6, 11.6, 5, "bright"),
        drum("y", (8, 0, 6.8), 5.2, (8.6, 9.2), metal, sides=16),
    ])
    hub = (8, 9, 6.8)
    jobs = []
    for k in range(4):
        turn = ("y", 90 * k, hub)
        jobs += [drum("y", (8, 0, 10.4), 1.2, (10, 10.8), "brass", sides=8, turn=turn), box(7.6, 10.8, 10, 8.4, 11.3, 10.8, "bright", turn=turn)]
    table = group([drum("y", hub, 4.8, (9.2, 10), "bright", metal, sides=16), drum("y", hub, 1, (10, 11.4), "brass", sides=8), *jobs],
                  swing("y", hub, curve(beat, [(0, 0), (.7, 90), (beat, 90)], ease=True)))
    punch = group([drum("y", (8, 0, 10.4), .8, (12.6, 17), "bright", sides=8), box(7, 12.2, 9.4, 9, 13.4, 11.4, "red")],
                  slide((0, -1, 0), curve(beat, [(0, 0), (.9, 0), (1.05, 1.1), (1.25, 1.1), (1.6, 0), (beat, 0)])))
    top_axle = (0, 17.4, 9.6)
    drive = group([drum("x", top_axle, .7, (.2, 15.8), "steel", sides=8), *gear("x", top_axle, 1.8, (12.4, 13.8), metal, 6, tooth=.8),
                   box(7.2, 16.6, 8.8, 8.8, 19.2, 10.4, metal), *driven(top_axle)], spin("x", top_axle, beat))
    return rig((1, 1, 1), still, table, punch, drive, sparks((8, 11.4, 10.4), beat, 1.05, 3, count=5, up=1.6), lamp(14.8, 8.6, 2))


def bench():
    """Iron-age assembler: a timber bench turned by a crank wheel."""
    return _bench("timber", "bronze", "darkwood", lambda at: wheel("x", (0, at[1], at[2]), 3.6, (.2, 1.4), "timber", "darkwood", 4, hub=1, thick=1, sides=12))


def bench_iron():
    """The same bench in riveted iron, driven by a belt pulley and a balance wheel."""
    return _bench("green_rivet", "cast", "steel", lambda at: [*wheel("x", (0, at[1], at[2]), 4, (.1, 1.5), "cast", "red", 6, hub=1.2, thick=1, sides=14),
                                                             drum("x", (0, at[1], at[2]), 1.8, (14.4, 15.8), "belt", "brass", sides=10)])


def turret():
    """Steam-age assembler: a six-station turret below two rams, all off one line shaft. 2 x 2 x 2."""
    beat, hub = 2.4, (16, 9, 13)
    still = group([
        box(0, 0, 0, 32, 2, 32, "cast_rivet"), box(1, 2, 2, 31, 6.6, 30, "green_rivet"), box(.6, 5, 1.6, 31.4, 6.1, 30.4, "brass"),
        *[box(x, 2.6, 1.4, x + 6, 5, 2, "vent") for x in (3, 13, 23)],
        drum("y", hub, 11.4, (6.6, 7.6), "cast", sides=24),
        # columns, crown and the two ram housings
        *[box(x, 6.6, 23, x + 4, 28, 28, "green_rivet") for x in (1.4, 26.6)], box(0, 26, 21, 32, 30, 30, "green_rivet"), box(-.2, 27, 20.8, 32.2, 28, 30.2, "brass"),
        *[box(x - 3, 17, 15.4, x + 3, 27.4, 22, "cast_rivet") for x in (9.4, 22.6)], *[box(x - 3.4, 20, 15, x + 3.4, 21.4, 22, "red") for x in (9.4, 22.6)],
        # parts hoppers either side at the back
        *[box(x, 6.6, 24, x + 6, 15, 29, "steel_rivet") for x in (6.6, 19.4)], box(7.2, 14.4, 24.6, 12, 15.6, 28.4, "copper"), box(20, 14.4, 24.6, 24.8, 15.6, 28.4, "ore"),
        *[box(x, 8, 20.4, x + 3, 11, 24.4, "brass", turn=("x", 24, (x, 11, 24))) for x in (8, 21)],
        drum("z", (28.6, 13.4, 0), 2, (22, 23), "brass", "gauge", sides=12),
        *[box(x, 30, 22.4, x + 2, 34.6, 27, "cast") for x in (2.6, 27.4)],
    ])
    jobs = []
    for k in range(6):
        turn = ("y", 60 * k + 30, hub)
        jobs += [box(14, 9.2, 19.4, 18, 10, 23.4, "steel", turn=turn), drum("y", (16, 0, 21.4), 1.5, (10, 11.2), "brass", sides=8, turn=turn),
                 box(15.4, 11.2, 20.8, 16.6, 12.2, 22, "bright", turn=turn)]
    table = group([drum("y", hub, 11, (7.6, 9.2), "bright", "steel", sides=24), drum("y", hub, 3, (9.2, 11), "brass", sides=10), drum("y", hub, 1.4, (11, 14), "cast", sides=8), *jobs],
                  swing("y", hub, curve(beat, [(0, 0), (.8, 60), (beat, 60)], ease=True)))
    rams = []
    for n, x in enumerate((9.4, 22.6)):
        hit = 1.15 + .5 * n
        rams.append(group([drum("y", (x, 0, 17.4), 1.4, (15, 22), "bright", sides=10), box(x - 1.8, 13.8, 15.6, x + 1.8, 15.4, 19.2, "red")],
                          slide((0, -1, 0), curve(beat, [(0, 0), (hit - .15, 0), (hit, 1.7), (hit + .15, 1.7), (hit + .5, 0), (beat, 0)]))))
        rams += sparks((x, 12.4, 17.4), beat, hit, 5, count=6)
    at = (0, 34, 24.7)
    shaft = group([drum("x", at, 1, (-.4, 32.4), "bright", sides=8), *wheel("x", at, 6.4, (13.4, 15.6), "cast", "red", 6, thick=1.6, sides=18),
                   drum("x", at, 2.6, (6.6, 9.6), "belt", "brass", sides=12), drum("x", at, 2.6, (22, 25), "belt", "brass", sides=12)], spin("x", at, beat / 2))
    belts = group([box(x, 25, z, x + 2.4, 34, z + .5, "belt") for x in (6.9, 22.3) for z in (22.2, 26.8)])
    return rig((2, 2, 2), still, belts, table, rams, shaft, puffs((30, 34, 28), 14, 4, beat * 1.5, 1.6, "puff", (3, 2)), lamp(29.6, 6.6, 3))


def _hearth(shell, band, base, stack):
    """A round crucible in a fire box: two metals slide in, a paddle stirs, bright alloy runs into a mould."""
    beat, pot = 3.0, (8, 0, 9.4)
    still = group([
        box(0, 0, 0, 16, 1.6, 16, base), box(1.4, 1.6, 4, 14.6, 8, 15.4, shell), box(1.4, 1.6, 2.6, 4, 8, 4, shell), box(12, 1.6, 2.6, 14.6, 8, 4, shell), box(4, 6.4, 2.6, 12, 8, 4, shell),
        box(1, 8, 2.2, 15, 9, 15.8, band),
        drum("y", pot, 5.4, (9, 13.4), "ceramic", band, hollow=4.2, sides=14), drum("y", pot, 5.8, (12.2, 13.6), band, hollow=4.4, sides=14),
        # two feed chutes, one per metal
        box(.4, 12.4, 12, 4.4, 13.2, 16, band), box(.4, 13.2, 12, 1, 16, 16, band), box(11.6, 12.4, 12, 15.6, 13.2, 16, band), box(15, 13.2, 12, 15.6, 16, 16, band),
        box(1.2, 13.2, 13, 3.8, 14.6, 15.6, "copper"), box(12.2, 13.2, 13, 14.8, 14.6, 15.6, "ingot"),
        # pouring lip and mould
        box(7, 10.2, 2.4, 9, 11, 5, band), box(5, 1.6, -.2, 11, 3, 2.4, "graphite"),
        # stirrer bridge
        box(1.6, 9, 9, 2.6, 18, 10, band), box(13.4, 9, 9, 14.4, 18, 10, band), box(1.2, 17.4, 8.6, 14.8, 18.6, 10.2, band),
        *stack,
    ])
    melt = group([drum("y", pot, 4.2, (11.4, 11.9), "hot", sides=14, glow=True)], when=["run"])
    crust = group([drum("y", pot, 4.2, (11, 11.4), "soot", sides=14)], when=["idle", "fault"])
    fire = group([box(4, 1.8, 3.6, 12, 6.4, 4, "ember", glow=True)], when=["run"])
    dead = group([box(4, 1.8, 3.6, 12, 6.4, 4.1, "soot")], when=["idle", "fault"])
    flames = [group([box(x, 1.7, 2.9, x + 1.5, 1.7 + t, 3.5, "fire", glow=True)], swell((x + .7, 1.7, 3.2), curve(p, [(0, .6), (p * .4, 1.1), (p * .7, .75), (p, .6)], phase=x)), when=["run"])
              for x, t, p in ((4.4, 2.8, .7), (6.4, 4, .9), (8.4, 3.4, .75), (10.2, 2.6, .6))]
    paddle = group([drum("y", pot, .6, (11, 19.4), "steel", sides=6), box(5, 11.2, 9, 11, 13, 9.8, "cast"), *gear("y", pot, 2, (18.7, 19.8), band, 8, tooth=.8)], spin("y", pot, 1.5))
    charge = [group([box(x - 1, 13.4, 13, x + 1, 14.4, 15, tex)], shown((x, 13.9, 14), beat, .2, 1.2), slide((d, 0, -3.4), curve(beat, [(0, 0), (.3, 0), (1.2, 1), (beat, 1)], ease=True)), when=["run"])
              for x, d, tex in ((2.5, 3, "copper"), (13.5, -3, "ingot"))]
    stream = group([box(7.5, 2.6, 1.7, 8.5, 10.4, 2.5, "hot", glow=True)], shown((8, 10.4, 2.1), beat, 1.6, 2.5), when=["run"])
    cast = group([box(5.8, 2.7, .3, 10.2, 3.2, 2, "hot", glow=True)], shown((8, 2.9, 1.2), beat, 1.8, 2.9), when=["run"])
    return rig((1, 1, 1), still, melt, crust, fire, dead, flames, paddle, charge, stream, cast, puffs((8, 14, 12.4), 14, 4, 3.5, .9, "puff", (2, 3)), lamp(14.6, 9, 3.4))


def hearth():
    """Bronze-age alloy furnace: brick and stone."""
    return _hearth("brick", "bronze", "stone", [])


def hearth_iron():
    """Iron-age alloy furnace: a riveted jacket with a stove pipe."""
    return _hearth("cast_rivet", "steel", "brick", [drum("y", (13.4, 0, 13.8), 1.3, (9, 12.4), "copper", sides=8)])


def foundry():
    """Steam-age alloy furnace: two melting shafts feed a tilting ladle over a row of moulds. 2 x 3 x 2."""
    beat, tip = 5.0, (16, 17, 9)
    shafts = []
    for x, top in ((8, "copper"), (24, "ingot")):
        c = (x, 0, 23)
        shafts += [drum("y", c, 7.4, (2, 5), "stone", sides=16), drum("y", c, 6.6, (5, 34), "brick", sides=16), *[drum("y", c, 7.1, (y, y + 1.4), "cast", sides=16) for y in (8, 16, 24, 32.4)],
                   drum("y", c, 7.6, (34, 35.4), "cast_rivet", sides=16), drum("y", c, 3, (35.4, 46), "cast_rivet", hollow=2, sides=12), drum("y", c, 3.5, (44.6, 46), "brass", hollow=2, sides=12),
                   box(x - 2.4, 26, 15.4, x + 2.4, 30.6, 17.4, "steel_rivet"), box(x - 1.8, 30.2, 15.6, x + 1.8, 31.2, 17.2, top),
                   box(x + (1 if x < 16 else -5), 20.4, 12.6, x + (5 if x < 16 else -1), 21.6, 17.4, "ceramic")]
    still = group([
        box(0, 0, 0, 32, 2, 32, "cast_rivet"), *shafts,
        *[box(x, 2, 7.4, x + 2.4, 18.6, 10.6, "green_rivet") for x in (4.4, 25.2)], *[box(x, 15.6, 7, x + 2.8, 18.4, 11, "brass") for x in (4.2, 25)],
        box(0, 2, 1.4, 32, 3.2, 2.2, "steel"), box(0, 2, 5.2, 32, 3.2, 6, "steel"),
        drum("x", (0, 12, 29.4), 1.6, (2, 30), "copper", sides=8), *[drum("y", (x, 0, 29.4), 1.2, (2, 12), "copper", sides=8) for x in (3, 29)],
    ])
    eyes = [group([box(x - 1.6, 9.6, 16, x + 1.6, 12.8, 16.6, tex, glow=tex == "fire")], when=when) for x in (8, 24) for tex, when in (("fire", ["run"]), ("soot", ["idle", "fault"]))]
    tilt = swing("x", tip, curve(beat, [(0, 0), (2.4, 0), (3.1, -38), (4, -38), (4.7, 0), (beat, 0)], ease=True))
    ladle = group([drum("y", (16, 0, 9), 5.4, (11, 20), "cast_rivet", hollow=4.4, sides=14), drum("y", (16, 0, 9), 5.4, (10, 11.4), "cast", sides=14), drum("y", (16, 0, 9), 5.8, (18.4, 19.6), "red", hollow=4.6, sides=14),
                   drum("x", (0, 17, 9), 1.2, (5, 27), "bright", sides=8), box(14.6, 18, 2.8, 17.4, 19, 5, "cast"), *wheel("x", (0, 17, 9), 3.8, (27.8, 29), "red", "steel", 6, hub=1.2, thick=1, sides=14)], tilt)
    metal = group([drum("y", (16, 0, 9), 4.4, (17, 17.6), "hot", sides=14, glow=True)], tilt, when=["run"])
    fill = [group([box(x - .7, 17.6, 12, x + .7, 21.2, 13.4, "hot", glow=True)], shown((x, 21, 12.6), beat, .3, 1.8), when=["run"]) for x in (12, 20)]
    pour = group([box(15.3, 5, 2.9, 16.7, 14.4, 4.1, "hot", glow=True)], shown((16, 14.4, 3.5), beat, 3, 4), when=["run"])
    step = slide((1, 0, 0), curve(beat, [(0, 0), (.4, 0), (2.2, 8), (beat, 8)], ease=True))
    moulds = group([box(x, 3.2, .8, x + 6.6, 5.4, 6.6, "graphite") for x in (4.7, 12.7)], step)
    ends = [group([box(x, 3.2, .8, x + 6.6, 5.4, 6.6, "graphite")], swell((x + 3.3, 3.2, 3.7), curve(beat, keys)), step)
            for x, keys in ((-3.3, [(0, 0), (.4, 0), (1.4, 1), (beat, 1)]), (20.7, [(0, 1), (1.2, 1), (2.2, 0), (beat, 0)]))]
    casts = [group([box(12.7 + 1, 5, 1.8, 12.7 + 5.6, 5.7, 5.6, "dull", glow=True)], step, shown((16, 5, 3.7), beat, 0, 1.5), when=["run"]),
             group([box(4.7 + 1, 5, 1.8, 4.7 + 5.6, 5.7, 5.6, "hot", glow=True)], step, shown((8, 5, 3.7), beat, 3.3, beat), when=["run"])]
    smoke = [p for x in (8, 24) for p in puffs((x, 46, 23), 20, 4, 5, 1.7, "smoke", (6, 4))]
    return rig((2, 3, 2), still, eyes, ladle, metal, fill, pour, moulds, ends, casts, smoke, sparks((16, 6, 3.6), beat, 3.2, 7, count=10, life=.7, up=5), lamp(30, 2, 4))


def arc():
    """Electric-age alloy furnace: three graphite electrodes strike an arc through the roof. 3 x 3 x 3."""
    beat, c = 4.0, (22, 0, 20)
    spots = [(22, 16.4), (18.8, 22), (25.2, 22)]
    still = group([
        box(0, 0, 0, 48, 2, 48, "cast_rivet"), box(0, 2, .4, 48, 2.6, 1.6, "hazard"),
        *[box(x, 2, 8, x + 5, 9, 32, "green_rivet") for x in (6, 33)],
        drum("y", c, 13, (6, 10), "cast", sides=20), drum("y", c, 15, (10, 22), "steel_rivet", "cast", sides=20), *[drum("y", c, 15.6, (y, y + 1.4), "red", sides=20) for y in (11.4, 19.6)],
        drum("y", c, 14.4, (22, 24), "cast", sides=20), drum("y", c, 11, (24, 26), "ceramic", sides=20), *[drum("y", (x, 0, z), 2.3, (26, 27.4), "copper", sides=10) for x, z in spots],
        # tap spout, slag door and the ladle in its pit
        box(19.6, 11.6, 1.6, 24.4, 13, 6.6, "ceramic"), box(19, 13, 1.6, 20, 14.6, 6.6, "cast"), box(24, 13, 1.6, 25, 14.6, 6.6, "cast"),
        box(18.6, 14.6, 4.6, 25.4, 19, 5.6, "cast_rivet"),
        drum("y", (22, 0, 3.4), 3, (2, 7), "cast_rivet", hollow=2.2, sides=12),
        # electrode mast and transformer house
        box(19, 2, 37, 25, 46, 41, "green_rivet"), *[box(x, 2, 36.4, x + 1.4, 46, 37, "bright") for x in (19.4, 23.2)], box(18, 45, 36, 26, 47, 42, "cast"),
        box(38, 2, 26, 47.6, 27, 47.6, "gray"), box(37.6, 27, 25.6, 48, 28.4, 48, "cast"), box(39, 7, 25.6, 46.6, 15, 26, "vent"), box(40, 17, 25.5, 46, 23, 26, "screen", glow=True),
        *[drum("y", (42.6, 0, z), 1.4, (28.4, 34), "ceramic", sides=8) for z in (31, 37, 43)], *[drum("y", (42.6, 0, z), 2, (y, y + .8), "white", sides=10) for z in (31, 37, 43) for y in (29.6, 31.4)],
        *[box(24, 33.2, z - .5, 43, 34.4, z + .5, "copper") for z in (37, 43)], box(1, 2, 38, 14, 20, 47, "cast_rivet"), box(2.4, 5, 37.6, 12.6, 17, 38, "vent"),
        drum("y", (7.6, 0, 42.4), 3, (20, 44), "steel", sides=12),
    ])
    dip = lambda k: slide((0, -1, 0), curve(beat, [(0, 0), (.5 + .1 * k, 3), (1.4, 2.2 + .5 * k), (2.3, 3), (3, 2.4), (3.5, 0), (beat, 0)], ease=True))
    rods = [group([drum("y", (x, 0, z), 1.5, (24.6, 43), "graphite", sides=10), box(x - 2.2, 36, z - 2.2, x + 2.2, 38.4, z + 2.2, "copper"), box(x - .9, 36.6, z + 2.2, x + .9, 37.8, 36.4, "copper"),
                   box(x - 1.3, 35.6, 35.4, x + 1.3, 38.8, 37.2, "red")], dip(k)) for k, (x, z) in enumerate(spots)]
    glow = group([box(20, 13, 4.4, 24, 17.6, 4.7, "fire", glow=True)], swell((22, 15, 4.6), curve(.5, [(0, .92), (.2, 1), (.35, .95), (.5, .92)])), when=["run"])
    cold = group([box(20, 13, 4.4, 24, 17.6, 4.7, "soot")], when=["idle", "fault"])
    arcs = [group([box(x - .4, 26, z - 2.6 + 5 * (k % 2), x + .4, 28.4, z - 2.2 + 5 * (k % 2), "cyan", glow=True)], shown((x, 27, z), .7, .1 * k, .1 * k + .12), when=["run"]) for k, (x, z) in enumerate(spots)]
    stream = group([box(21.2, 5.6, 1.8, 22.8, 12.4, 3.2, "hot", glow=True)], shown((22, 12.4, 2.5), beat, 2.8, 3.8), when=["run"])
    bath = group([drum("y", (22, 0, 3.4), 2.2, (5.4, 6.2), "hot", sides=12, glow=True)], shown((22, 5.6, 3.4), beat, 3, beat), when=["run"])
    return rig((3, 3, 3), still, rods, glow, cold, arcs, stream, bath, puffs((22, 27, 20), 20, 5, 4, 2, "puff", (6, 4)), sparks((22, 7, 2.6), beat, 3, 7, count=10, life=.7, up=5), lamp(44, 2, 4))


RIGS = {"windmill": windmill, "assembly_bench": bench, "assembly_bench_iron": bench_iron, "assembly_turret": turret,
        "alloy_hearth": hearth, "alloy_hearth_iron": hearth_iron, "alloy_foundry": foundry, "arc_furnace": arc}
BLOCKS = {
    "wind_hub": "windmill", "assembler": "assembly_bench", "assembler_t2": "assembly_bench_iron", "assembler_t3": "assembly_turret",
    "alloyer_t1": "alloy_hearth", "alloyer_t2": "alloy_hearth_iron", "alloyer_t3": "alloy_foundry", "alloyer_t4": "arc_furnace",
}
GAPS = {"windmill": [(0, 0, 0), (2, 0, 0), (0, 1, 0), (2, 1, 0)]}
