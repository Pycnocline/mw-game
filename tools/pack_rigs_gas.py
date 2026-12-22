"""Electrolysers and air separators of the steam and electric ages, several blocks each."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, swell, wheel
from pack_rigs_hearth import bubbles
from pack_rigs_process import engine

RUN = ["run"]


def pulse(solids, at, period=1.2, phase=0.0, low=.4):
    return group(solids, swell(at, curve(period, [(0, low), (period / 2, 1), (period, low)], phase=phase)), when=RUN)


def cell_row():
    """A steam dynamo feeds three vats in a row over heavy copper bars. 4 x 3 x 2."""
    fixed, moving = engine(9, 25, rod=.9)
    vats = (24, 38, 52)
    still = group([
        box(0, 0, 0, 64, 2.4, 32, "cast_rivet"), box(0, 2.4, 0, 64, 3, 1, "hazard"), *[box(x - 6, 2.4, 4, x + 6, 4, 27, "cast") for x in vats], *[box(x - 6, 4, z, x + 6, 16, z + 1.4, "timber") for x in vats for z in (4, 25.6)], *[box(x + s, 4, 5.4, x + s + 1.4, 16, 25.6, "timber") for x in vats for s in (-6, 4.6)], *[box(x - 4.6, 4, 5.4, x + 4.6, 14, 25.6, "water") for x in vats], *[box(x - 6.3, h, 3.7, x + 6.3, h + 1.2, 27.3, "bronze") for x in vats for h in (5.4,)], *[box(x - 6.3, 13, 3.6, x + 6.3, 14.2, 4.2, "bronze") for x in vats],
        # bus bars on posts
        *[box(16, 24, z, 62, 26, z + 1.6, "copper") for z in (8, 21)], *[box(x, 2.4, z, x + 1.8, 24, z + 1.6, "cast_rivet") for x in (16, 60) for z in (8, 21)], *[box(x - .3, 22.6, z - .3, x + 2.1, 24, z + 1.9, "ceramic") for x in (16, 60) for z in (8, 21)],
        # dynamo
        box(2, 2.4, 3, 15, 5, 17, "cast"), drum("z", (8.5, 12, 0), 6.4, (6, 14), "green_rivet", "cast", hollow=4.4, sides=16), *[box(7, 12 + 4, 6.4, 10, 12 + 6.8, 13.6, "coil", turn=("z", 90 * k + 45, (8.5, 12, 0))) for k in range(4)], box(8, 18, 9, 9.4, 25, 10.6, "copper"), box(8, 24, 9, 17, 25.4, 10.6, "copper"), *fixed,
        # gas main
        drum("x", (0, 34, 28), 2, (18, 62), "bright", sides=12), *[drum("y", (x, 0, 28), 1.1, (14, 34), "bright", sides=8) for x in vats], box(57, 30, 25.6, 64, 48, 32, "red"), *[box(57 - .3, h, 25.3, 64, h + 1.4, 32, "brass") for h in (31, 45.6)],
    ])
    rotor = group([drum("z", (8.5, 12, 0), 3.8, (5, 15), "coil", "copper", sides=12), drum("z", (8.5, 12, 0), 1, (2, 20), "steel", sides=8), box(8, 9, 4.2, 9, 15, 5, "brass")] + wheel("z", (8.5, 12, 0), 5.4, (16, 18), "red", "brass", 4, hub=1.4, thick=1.4, sides=16), spin("z", (8.5, 12, 0), .9))
    racks = [group([*[box(x - 4 + 2 * k, 6, 7, x - 3.2 + 2 * k, 18, 24, "copper" if k % 2 else "bright") for k in range(4)], *[box(x - 4.6, 18, z, x + 4.6, 19.4, z + 1.4, "steel") for z in (8, 21)], *[box(x - .6, 19.4, z, x + .6, 24, z + 1.2, "copper") for z in (8.2, 21.2)]], slide((0, 1, 0), curve(6, [(0, 0), (3, 1.4), (6, 0)], ease=True, phase=2 * n))) for n, x in enumerate(vats)]
    fizz = [b for x in vats for b in bubbles(x - 4, x + 4, 13.8, 16.6, 6.2, 5, 1.1, .6)]
    arcs = [pulse([box(8, 17.4, 5, 9.4, 18.8, 6.2, "cyan", glow=True)], (8.7, 18, 5.6), .4)]
    return rig((4, 3, 2), still, rotor, racks, fizz, arcs, moving, lamp(18, 26, 9))


def cell_stack():
    """A bolted stack of plates splits liquid; two glass-fronted drums part the gases. 5 x 3 x 2."""
    y, z = 15, 14
    still = group([
        box(0, 0, 0, 80, 2.4, 32, "graphite"), box(0, 2.4, 0, 80, 3, 1, "hazard"), *[box(4, 5, b, 50, 7, b + 2, "gray") for b in (7, 19)], *[box(x, 2.4, 6, x + 3, 7, 22, "gray") for x in (6, 45)], *[drum("x", (0, y, z), 9, (x, x + 3), "green", "green_rivet", sides=20) for x in (4, 47)], *[drum("x", (0, y, z), 8, (8.6 + 2.4 * k, 10 + 2.4 * k), "white" if k % 2 else "copper", sides=20) for k in range(16)], drum("x", (0, y, z), 7.4, (7, 47), "graphite", sides=20), *[box(3, y + 8, z - .6, 51, y + 9.2, z + .6, "bright", turn=("x", 60 * k + 30, (0, y, z))) for k in range(6)],
        *[box(x, y - 2, 4, x + 1.6, y + 2, 7, "copper") for x in (5, 47.8)], *[box(x, 2.4, 3.4, x + 1.6, y, 5, "copper") for x in (5, 47.8)],
        # gas drums on a frame
        *[box(x, 2.4, b, x + 2.4, 33, b + 2, "gray") for x in (4, 46) for b in (26, 30)], *[drum("x", (0, 38, b), 5, (6, 48), "white", "graphite", sides=18) for b in (14, 26)], *[drum("x", (0, 38, b), 5.4, (x, x + 1.4), t, sides=18) for b, t in ((14, "cyan"), (26, "red")) for x in (9, 43)], *[box(20, 35.4, 8.6, 34, 40.6, 9.4, "graphite")], box(21, 36, 8.2, 33, 38.6, 8.9, "water"), *[drum("y", (x, 0, z), 1.2, (23, 34), "bright", sides=8) for x in (12, 42)], *[box(x, 31, 10, x + 2.4, 33.4, 31, "gray") for x in (4, 46)], *[box(x, 24, 12, x + 2.4, 33, 16, "gray") for x in (4, 46)],
        # rectifier
        box(54, 2.4, 6, 79, 40, 31, "white"), box(54, 40, 6, 79, 42, 31, "graphite"), box(56, 25, 5.4, 68, 36, 6.1, "screen", glow=True), *[box(70, 24 + 3 * k, 5.4, 77, 25.6 + 3 * k, 6.1, "vent") for k in range(4)], box(56, 7, 5.4, 77, 20, 6.1, "vent"), box(54, 21.6, 5.4, 79, 22.8, 6.1, "cyan", glow=True), *[drum("y", (x, 0, 18), 1.6, (42, 46), "ceramic", "copper", sides=10) for x in (60, 66, 72)],
    ])
    fizz = bubbles(22, 32, 36.6, 39.4, 8.4, 6, 1.2, .5)
    run = [group([box(9.3 + 2.4 * k, y - 5, z - 8.9, 10.2 + 2.4 * k, y + 5, z - 7.9, "cyan", glow=True)], swell((9.7 + 2.4 * k, y, z - 8.4), curve(1.6, [(0, .2), (.3, 1), (.8, .2), (1.6, .2)], phase=1.6 - .1 * k)), when=RUN) for k in range(0, 16)]
    gas = [group([box(x - .7, 24, z - 1.9, x + .7, 25.6, z - 1, "froth")], slide((0, 1, 0), curve(1, [(0, 0), (1, 8)], phase=.5 * n + p)), when=RUN) for x, p in ((12, 0), (42, .25)) for n in range(2)]
    return rig((5, 3, 2), still, fizz, run, gas, lamp(74, 42, 26))


def cold_column():
    """A steam compressor packs air into a tall banded column that drips cold liquid. 3 x 4 x 2."""
    at, turn = (12, 0, 17), 1.6
    fixed, moving = engine(41, 25, rod=.8)
    crank = (29, 12, 0)
    still = group([
        box(0, 0, 0, 48, 2.4, 32, "cast_rivet"), box(0, 2.4, 0, 48, 3, 1, "hazard"), drum("y", at, 10.6, (2.4, 6), "stone", sides=20), drum("y", at, 9.4, (6, 24), "green_rivet", "cast_rivet", sides=20), drum("y", at, 7.4, (24, 58), "copper", "cast", sides=18), drum("y", at, 4, (58, 63), "brass", sides=14), *[drum("y", at, 8.2, (h, h + 1.6), "brass", sides=18) for h in (24, 32, 40, 48, 56)], *[drum("y", at, 10, (h, h + 1.4), "brass", sides=20) for h in (6, 22.6)],
        *[drum("y", (12, 0, 7.6), 1.4, (12, 20), "water", "brass", sides=8)], box(10, 11, 6.6, 14, 12, 8.4, "brass"), box(10, 20, 6.6, 14, 21, 8.4, "brass"), box(11, 6, 3, 13, 7.4, 8, "bright"), drum("y", (12, 0, 3.6), 2.6, (2.4, 3.6), "steel", "water", sides=12),
        # compressor frame and pipe to the column
        box(24, 2.4, 6, 34, 6, 30, "cast"), *[box(28, 6, b, 30, 14, b + 2, "green_rivet") for b in (8, 27)], drum("y", (29, 0, 17), 4, (20, 32), "red", "brass", sides=14), *[drum("y", (29, 0, 17), 4.6, (h, h + 1.2), "brass", sides=14) for h in (20, 30.8)], *[box(x, 6, 16, x + 1.4, 20, 18, "green_rivet") for x in (24.6, 32)], drum("y", (29, 0, 17), 1.3, (32, 42), "copper", sides=8), drum("x", (0, 42, 17), 1.3, (17, 30), "copper", sides=8), *fixed,
    ])
    fly = group([*wheel("z", crank, 9, (21, 24), "red", "brass", 6, hub=2, thick=2, sides=20), drum("z", crank, 1.2, (8, 29), "steel", sides=8), box(28, 12, 15.6, 30, 16.4, 18.4, "cast")], spin("z", crank, turn))
    rod = group([drum("y", (29, 0, 17), 1.1, (12, 22), "bright", sides=8)], slide((0, 1, 0), curve(turn, [(0, 3), (turn / 2, -3), (turn, 3)], ease=True)))
    drip = [group([box(11.4, 5, 3, 12.6, 6.2, 4.2, "cyan", glow=True)], slide((0, -1, 0), curve(.9, [(0, 0), (.9, 2.4)], phase=.3 * k)), when=RUN) for k in range(3)]
    chill = [p for h, r in ((26, 9), (38, 9)) for p in puffs((12 - r, h, 12), 4, 3, 2.6, 1.6, "puff", (-1, -3))]
    return rig((3, 4, 2), still, fly, rod, drip, chill, moving, puffs((12, 64, 17), 9, 4, 2.6, 1.8, "puff"), lamp(3, 2.4, 28))


def cold_box():
    """A tall white cold box, a caged compressor and two tanks of liquid air. 6 x 6 x 3."""
    still = group([
        box(0, 0, 0, 96, 2.4, 48, "graphite"), box(0, 2.4, 0, 96, 3, 1, "hazard"),
        # cold box with ladder and platforms
        box(2, 2.4, 12, 34, 92, 46, "white"), *[box(1.4, h, 11.4, 34.6, h + 1.6, 46.6, "gray") for h in (22, 46, 70)], box(1, 92, 11, 35, 95, 47, "graphite"), box(2, 34, 11.4, 34, 35.4, 12.1, "cyan", glow=True), *[box(x, 3, 9.4, x + 1.2, 94, 10.4, "brass") for x in (24, 31)], *[box(25.2, 6 + 4.4 * k, 9.5, 31, 7 + 4.4 * k, 10.3, "brass") for k in range(20)], box(6, 8, 11.3, 18, 20, 12.1, "vent"), box(6, 52, 11.3, 20, 64, 12.1, "froth"),
        # two upright tanks
        *[drum("y", (x, 0, 34), 10, (10, 66), "white", "gray", sides=22) for x in (49, 73)], *[drum("y", (x, 0, 34), 7, (66, 70), "gray", sides=18) for x in (49, 73)], *[drum("y", (x, 0, 34), 10.4, (h, h + 1.8), t, sides=22) for x, t in ((49, "cyan"), (73, "green")) for h in (16, 58)], *[box(x + a, 2.4, 34 + b, x + a + 2.4, 12, 34 + b + 2.4, "gray") for x in (49, 73) for a in (-8, 5.6) for b in (-8, 5.6)],
        drum("x", (0, 74, 34), 1.6, (34, 74), "bright", sides=10), *[drum("y", (x, 0, 34), 1.6, (69, 75), "bright", sides=10) for x in (49, 73)],
        # compressor skid in front
        box(40, 2.4, 4, 94, 6, 21, "gray"), drum("x", (0, 14, 12.5), 6.4, (42, 58), "vent", "green", sides=18), *[drum("x", (0, 14, 12.5), 6.9, (x, x + 1.8), "green", sides=18) for x in (41.4, 57)], drum("x", (0, 14, 12.5), 8, (68, 75), "white", "gray", sides=22), drum("x", (0, 14, 12.5), 6.4, (78, 84), "white", "gray", sides=20), drum("y", (71.5, 0, 12.5), 2, (20, 28), "bright", sides=10), drum("z", (71.5, 28, 0), 2, (11, 25), "bright", sides=10), box(85, 2.4, 5, 95, 34, 20, "white"), box(86.2, 20, 4.4, 93.8, 31, 5.1, "screen", glow=True), box(85, 34, 5, 95, 35.4, 20, "graphite"), box(86, 2.4, 24, 96, 30, 47, "gray"), box(88, 30, 26, 94, 32, 45, "vent"),
        *[box(x, 6, 10, x + 2, 9, 15, "gray") for x in (46, 53, 70, 80)],
    ])
    shaft = group([drum("x", (0, 14, 12.5), 2, (58, 86), "bright", sides=12), drum("x", (0, 14, 12.5), 4.6, (61, 64), "red", sides=16), *[box(60.6, 14, 12, 64.4, 19, 13, "brass", turn=("x", 90 * k, (0, 14, 12.5))) for k in range(4)]], spin("x", (0, 14, 12.5), .6))
    rise = [pulse([box(x + 2.4 * k, 24, 23.2, x + 1.6 + 2.4 * k, 24 + 5 * (k + 1), 24.4, "cyan", glow=True)], (x + 2.4 * k, 24, 24), 2, .4 * k, .5) for x in (44, 68) for k in range(4)]
    return rig((6, 6, 3), still, shaft, rise, puffs((12, 95, 22), 16, 5, 4, 3.4, "puff", (3, 2)), puffs((49, 71, 34), 8, 3, 3, 1.8, "puff", (-2, 0)), puffs((8, 5, 10), 4, 3, 3, 2, "puff", (0, -5)), lamp(28, 95, 24))


RIGS = {f.__name__: f for f in (cell_row, cell_stack, cold_column, cold_box)}
BLOCKS = {"electrolyzer_t3": "cell_row", "electrolyzer_t4": "cell_stack", "air_separator_t3": "cold_column", "air_separator_t4": "cold_box"}
