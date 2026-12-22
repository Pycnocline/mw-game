"""One-block shop machines of the bronze and iron ages: stamp mill, small lathe, wire bench, screw press."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, puffs, rig, shown, slide, spin, swell, swing, wheel

RUN = ["run"]
AT_WORK = ["run", "idle"]


def stamp_mill():
    """Cams on a shaft lift three iron stamps and let them fall on the ore."""
    turn, y, z = 1.8, 9.6, 12
    still = group([
        box(0, 0, 0, 16, 2, 16, "cast"), box(1.6, 2, 2.4, 14.4, 3.4, 9.6, "steel_rivet"), box(1.6, 3.4, 2.4, 14.4, 5, 3.2, "cast_rivet"), box(1.6, 3.4, 8.8, 14.4, 6.4, 9.6, "cast_rivet"),
        *[box(x, 2, 3, x + 1.6, 15, 13.6, "timber") for x in (0, 14.4)], *[box(x - .1, y0, 2.8, x + 1.7, y0 + 1, 13.8, "cast_rivet") for x in (0, 14.4) for y0 in (3, 13)],
        box(0, 14, 4.4, 16, 15.6, 7.6, "darkwood"), box(1.6, 8, 4.6, 14.4, 9, 5.2, "darkwood"), box(1.6, 8, 6.9, 14.4, 9, 7.4, "darkwood"),
        *[box(x, 3.4, 4.2, x + 1.8, 4.6, 6.2, "ore", turn=("y", 20 * x, (x + 1, 4, 5))) for x in (3, 6.6, 10.4)],
        box(3, 1.6, .2, 13, 2.2, 2.4, "bright", turn=("x", -12, (8, 2, 2.4))),
    ])
    stamps, cams = [], [drum("x", (0, y, z), .9, (1.4, 14.6), "steel", sides=8)]
    for k, x in enumerate((4, 8, 12)):
        lift = curve(turn, [(0, 0), (.15, 0), (1.1, 3.2), (1.25, 3.2), (1.4, 0), (turn, 0)], phase=.6 * k)
        stamps.append(group([box(x - .7, 6.4, 5.3, x + .7, 13, 6.7, "steel"), box(x - 1.5, 4.6, 4.5, x + 1.5, 6.6, 7.5, "cast_rivet"), box(x - 1.1, 9.6, 5, x + 1.1, 10.8, 8.6, "brass")],
                            slide((0, 1, 0), lift), when=RUN))
        stamps.append(group([box(x - .7, 6.4, 5.3, x + .7, 13, 6.7, "steel"), box(x - 1.5, 4.6, 4.5, x + 1.5, 6.6, 7.5, "cast_rivet"), box(x - 1.1, 9.6, 5, x + 1.1, 10.8, 8.6, "brass")], when=["idle", "fault"]))
        cams.append(box(x - .6, y - .6, z - 3.4, x + .6, y + .6, z, "bronze", turn=("x", -120 * k, (0, y, z))))
    fly = wheel("x", (0, y, z), 3.6, (-.2, 1.2), "red", "brass", 4, thick=1.1, sides=12)
    return rig((1, 1, 1), still, stamps, group(cams + fly, spin("x", (0, y, z), turn)), puffs((8, 4.6, 3), 4, 3, 1.8, .7, "puff", (0, -2)), lamp(13, 15.6, 6))


def small_lathe(frame, casting, trim):
    """A belt-driven lathe on two legs."""
    axis = (0, 11, 7)
    still = group([
        *[box(x, 0, 3, x + 2.4, 6, 12, casting) for x in (1, 12.6)], box(1, 1.6, 6, 15, 2.6, 9, frame), box(.4, 6, 3.6, 15.6, 7.6, 11, frame), box(.4, 7.6, 4.2, 15.6, 8, 5.4, "bright"), box(.4, 7.6, 8.8, 15.6, 8, 10, "bright"),
        box(1, 7.6, 4, 4.6, 13.4, 10, casting), box(1.4, 13.4, 5, 4.2, 14, 9, trim), box(12.6, 7.6, 4.6, 15, 12.4, 9.4, casting), drum("x", axis, .8, (11.6, 12.8), "bright", sides=8),
        box(5, 5.2, 4, 12.4, 6, 10.6, "soot"),
    ])
    head = group([drum("x", axis, 2, (4.6, 6), "steel", sides=12), box(5.2, 12.6, 6.5, 6.4, 13.6, 7.5, "bright"), *wheel("x", axis, 2.8, (-.2, 1), trim, trim, 4, hub=.9, thick=.9, sides=12)], spin("x", axis, .9))
    work = group([drum("x", axis, 1.1, (6, 11.8), "copper", sides=10), drum("x", axis, 1.5, (7.4, 9), "brass", sides=10), box(6.2, 11.9, 6.7, 11.6, 12.3, 7.3, "bronze")], spin("x", axis, .9), when=AT_WORK)
    drive = group(wheel("x", (0, 4.6, 12.6), 3.2, (-.2, 1), "red", trim, 4, hub=1, thick=1, sides=12), spin("x", (0, 4.6, 12.6), 1.1))
    belt = group([box(0, 5.6, 7.8, .8, 6.1, 14.2, "leather", turn=("x", 48, (0, 7.6, 11))), box(0, 9.4, 4.8, .8, 9.9, 11.4, "leather", turn=("x", 48, (0, 7.6, 11)))])
    feed = slide((1, 0, 0), curve(6, [(0, 0), (4.8, 3.4), (5, 3.4), (5.8, 0), (6, 0)]))
    tool = group([box(6.2, 8, 3.4, 8.4, 9, 10.4, "steel_rivet"), box(6.8, 9, 3.6, 7.8, 11.4, 5, trim), box(7, 10.6, 4.4, 7.6, 11.3, 5.8, "bright")], feed)
    chips = [group([box(7, 10.8, 5, 7.6, 11.4, 5.6, "spark", glow=True)], swell((7.3, 11, 5.3), curve(.6, [(0, 1), (.6, 0)], phase=.2 * k)), slide((k * .4 - .4, 0, -1), curve(.6, [(0, 0), (.6, 3)], phase=.2 * k)),
                   slide((0, 1, 0), curve(.6, [(0, 0), (.2, 1), (.6, -3)], phase=.2 * k)), shown((7.3, 11, 5.3), 6, 0, 4.8), feed, when=RUN) for k in range(3)]
    return rig((1, 1, 1), still, head, work, drive, belt, tool, chips, lamp(2.8, 14, 7))


def wire_bench(frame, casting, trim):
    """Rod comes off one reel, squeezes through a die plate and winds on the other as wire."""
    y = 7.4
    reel = lambda x, r, tex: [drum("z", (x, y, 0), r, (5.4, 9.6), tex, "coil", sides=14), *[drum("z", (x, y, 0), 3.7, (a, a + .7), trim, sides=14) for a in (4.7, 9.6)],
                              box(x - .4, y, 4.4, x + .4, y + 3.4, 4.7, "bright"), drum("z", (x, y, 0), .7, (3.6, 12.6), "steel", sides=8)]
    still = group([
        box(0, 0, 1.6, 16, 1.6, 14.4, casting), *[box(x - 1, 1.6, z, x + 1, y + 1.2, z + 1.2, frame) for x in (3.8, 12.2) for z in (3, 11)],
        box(6.6, 1.6, 4, 9.4, 13, 11, casting), box(6.2, 9, 5.4, 9.8, 12.2, 9.6, trim), drum("x", (0, 10.6, 7.5), 1.1, (5.8, 10.2), "bright", "graphite", sides=10), box(6.4, 13, 3.8, 9.6, 14, 11.2, frame),
        box(10.4, 1.6, 12.4, 14.4, 5, 15, frame),
    ])
    lines = group([drum("x", (0, 10.6, 7.5), .5, (3.8, 6), "copper", sides=6), drum("x", (0, 10.6, 7.5), .28, (10, 12.2), "bright", sides=6)], when=AT_WORK)
    pay, take = group(reel(3.8, 3.1, "copper"), spin("z", (3.8, y, 0), -4)), group(reel(12.2, 3.1, "coil_across"), spin("z", (12.2, y, 0), -2.4))
    crank = group([*gear("z", (12.2, y, 0), 2.4, (12.8, 13.8), "brass", 8, .7), box(11.8, y - 4, 14, 12.6, y + .4, 14.8, "steel"), drum("z", (12.2, y - 3.7, 0), .6, (14.6, 16), "timber", sides=8)], spin("z", (12.2, y, 0), -2.4))
    return rig((1, 1, 1), still, lines, pay, take, crank, lamp(8, 14, 7.5))


def screw_press(frame, casting, trim):
    """A weighted bar spins the screw down and stamps a hot blank into a gear."""
    beat, z = 3.0, 6
    drop = lambda deep: slide((0, -1, 0), curve(beat, [(0, 0), (.6, 0), (1, deep), (1.3, deep), (2.2, 0), (beat, 0)]))
    still = group([
        box(1, 0, .6, 15, 2, 15.4, casting), box(3, 2, 2.4, 13, 3.6, 10, frame), box(4.6, 3.6, 3, 11.4, 4.4, 9, "bright"), box(4, 2, 10.4, 12, 12.6, 15, casting), box(4.6, 9.4, 3, 11.4, 12.6, 10.4, casting),
        box(4.4, 12.6, 2.8, 11.6, 13.2, 10.6, trim), *[box(x, 4, 10, x + .8, 9.4, 11, trim) for x in (4, 11.2)], box(5.4, 5, 10.1, 10.6, 8.6, 10.5, frame),
    ])
    yaw = swing("y", (8, 0, z), curve(beat, [(0, 0), (.6, 0), (1, 220), (1.3, 220), (2.2, 0), (beat, 0)], ease=True))
    bar = group([drum("y", (8, 0, z), .9, (8.4, 15), "thread", sides=8), box(1.4, 14.6, z - .5, 14.6, 15.4, z + .5, "steel"), *[drum("x", (0, 15, z), 1.3, (x, x + 2), "red", sides=8) for x in (.4, 13.6)]], yaw, drop(2.4))
    ram = group([box(6, 7, 4, 10, 9.4, 8, "steel_rivet"), drum("y", (8, 0, z), 1.6, (6.8, 7.2), "bright", sides=10)], drop(2.4))
    blank = group([drum("y", (8, 0, z), 1.7, (4.4, 5.4), "hot", sides=10, glow=True)], shown((8, 4.4, z), beat, .1, 1), when=RUN)
    done = group(gear("y", (8, 0, z), 1.9, (4.4, 4.9), "dull", 8, .7), shown((8, 4.4, z), beat, 1, 2.8), when=RUN)
    return rig((1, 1, 1), still, bar, ram, blank, done, lamp(13.4, 2, 3))


BRONZE, IRON = ("timber", "bronze", "brass"), ("green", "cast_rivet", "brass")
RIGS = {"stamp_mill": stamp_mill,
        **{f"{name}_{age}": lambda make=make, look=look: make(*look) for name, make in (("small_lathe", small_lathe), ("wire_bench", wire_bench), ("screw_press", screw_press))
           for age, look in (("bronze", BRONZE), ("iron", IRON))}}
BLOCKS = {
    "crusher_t2": "stamp_mill", "lathe_t1": "small_lathe_bronze", "lathe_t2": "small_lathe_iron", "wire_drawer_t1": "wire_bench_bronze",
    "wire_drawer_t2": "wire_bench_iron", "former_t1": "screw_press_bronze", "former_t2": "screw_press_iron",
}
