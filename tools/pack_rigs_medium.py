"""One-piece machines of several blocks: steam generator and assembly cell."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin, swell, swing, wheel


def steam_generator():
    """Boiler, cylinder, crank and flywheel driving a copper-wound dynamo. 3 x 2 x 2."""
    hub, crank, rod, turn = (35, 14.5), 5, 14, 2.0  # crank circle, connecting rod, seconds per turn
    body = group([
        box(0, 0, 0, 48, 2.5, 32, "cast_rivet"), box(0, 2.5, 0, 48, 3, 1.2, "hazard"),
        # firebox under the boiler
        box(3, 2.5, 13, 25, 8, 30, "brick"), box(5, 3.2, 12.4, 13, 7.6, 13, "cast_rivet"),
        box(15, 3.2, 12.4, 23, 7.6, 13, "cast_rivet"),
        drum("x", (0, 17, 21.5), 9.5, (3, 26), "green", "green_rivet", sides=16),
        *[drum("x", (0, 17, 21.5), 9.9, (x, x + 1.4), "brass", sides=16) for x in (4.5, 13.8, 23)],
        drum("x", (0, 17, 21.5), 6, (2.2, 3), "cast", "cast", sides=12), drum("x", (0, 17, 21.5), 1.4, (1.4, 2.2), "brass", sides=8),
        # steam dome and chimney
        drum("y", (15, 0, 21.5), 3.2, (25.5, 30), "brass", sides=12), drum("y", (15, 0, 21.5), 1.5, (30, 31.5), "bright", sides=8),
        drum("y", (7, 0, 21.5), 2.8, (25, 40), "cast", hollow=1.9, sides=12), drum("y", (7, 0, 21.5), 3.6, (38, 40.5), "brass", hollow=1.9, sides=12),
        # cylinder on its cradle, fed by a pipe from the dome
        box(3, 2.5, 3, 14, 10.5, 9, "cast"), drum("x", (0, 14.5, 6), 4, (3, 14), "red", "cast", sides=12),
        drum("x", (0, 14.5, 6), 4.5, (2.4, 3.6), "brass", sides=12), drum("x", (0, 14.5, 6), 4.5, (13.4, 14.6), "brass", sides=12),
        box(6, 18.2, 4, 12, 20.4, 8, "brass"), drum("y", (9, 0, 6), 1, (20, 27.5), "copper", sides=8),
        drum("z", (9, 27.5, 0), 1, (5, 21), "copper", sides=8), drum("x", (0, 27.5, 21.5), 1, (8, 15), "copper", sides=8),
        # guide bars for the crosshead
        box(14, 12, 4.8, 28, 12.7, 7.2, "bright"), box(14, 16.3, 4.8, 28, 17, 7.2, "bright"), box(27, 2.5, 5, 28.4, 17, 7, "cast"),
        # bearings, dynamo and its feet
        box(33, 2.5, 9.4, 37, 12.6, 11.4, "cast"), drum("z", (*hub, 0), 2.4, (9, 11.8), "brass", sides=10),
        box(28, 2.5, 13.5, 44, 6, 29.5, "cast_rivet"),
        drum("z", (36, 15, 0), 9.5, (13.5, 16), "cast", "cast_rivet", hollow=6.5, sides=16),
        drum("z", (36, 15, 0), 9, (16, 26.5), "coil_across", sides=16), drum("z", (36, 15, 0), 9.6, (20.2, 22.2), "green", sides=16),
        drum("z", (36, 15, 0), 9.5, (26.5, 29.5), "cast", "cast_rivet", sides=16),
        box(31, 23.5, 17, 41, 25.5, 25.5, "green_rivet"),
        *[drum("y", (x, 0, 21), 1.5, (25.5, 29), "ceramic", sides=8) for x in (33.5, 38.5)],
        *[drum("y", (x, 0, 21), .8, (29, 30.6), "copper", sides=8) for x in (33.5, 38.5)],
        drum("z", (20, 17, 0), 2.6, (10.6, 12.4), "brass", "gauge", sides=12),
    ])
    glow = group([box(6, 4, 12, 12, 6.8, 12.5, "fire", glow=True), box(16, 4, 12, 22, 6.8, 12.5, "fire", glow=True)], when=["run"])
    bars = group([box(x, 3.6, 11.6, x + .7, 7.2, 12.1, "cast") for x in (7.2, 9, 10.8, 17.2, 19, 20.8)])
    steps, lean, reach = 32, [], []
    for i in range(steps + 1):
        a = math.tau * i / steps
        px, py = crank * math.cos(a), crank * math.sin(a)
        t = turn * i / steps
        reach.append((t, px - math.sqrt(rod ** 2 - py ** 2)))
        lean.append((t, math.degrees(math.asin(py / rod))))
    cx, cy = hub
    slide_x = slide((1, 0, 0), curve(turn, reach))
    wheel_spin = spin("z", (cx, cy, 0), turn)
    flyw = group(wheel("z", (cx, cy, 0), 12, (6.4, 8.8), "red", "brass", 6, hub=2.6, thick=2.6, sides=24)
                 + [drum("z", (cx, cy, 0), 1.2, (3.6, 14), "bright", sides=8),
                    box(cx - 1.4, cy - 1.5, 4.9, cx + crank + 1.4, cy + 1.5, 6.4, "steel"),
                    drum("z", (cx + crank, cy, 0), 1, (3, 5), "bright", sides=8)], wheel_spin)
    con = group([box(cx, cy - .9, 3.4, cx + rod, cy + .9, 4.7, "bright"), drum("z", (cx, cy, 0), 1.7, (3.2, 4.9), "brass", sides=10),
                 drum("z", (cx + rod, cy, 0), 1.8, (3.2, 4.9), "brass", sides=10)], swing("z", (cx, cy, 0), curve(turn, lean)), slide_x)
    head = group([box(cx - 1.8, cy - 1.8, 4.7, cx + 1.8, cy + 1.8, 7.4, "steel"),
                  drum("x", (0, cy, 6), .9, (cx - 13, cx - 1.5), "bright", sides=8)], slide_x)
    rotor = group([drum("z", (36, 15, 0), 2.4, (13, 16.4), "brass", sides=10)]
                  + [box(36.4, 14.2, 14, 42, 15.8, 14.8, "coil", turn=("z", 60 * k, (36, 15, 0))) for k in range(6)],
                  spin("z", (36, 15, 0), turn / 2))
    arcs = [group([box(34.3, 29.6 + .5 * k, 20.7, 37.7, 30.1 + .5 * k, 21.3, "cyan", glow=True, turn=("z", 10 * (1 - 2 * k), (36, 30, 21)))],
                  swell((36, 30, 21), curve(.5, [(0, 0), (.1 + .2 * k, 0), (.101 + .2 * k, 1), (.2 + .2 * k, 1), (.201 + .2 * k, 0), (.5, 0)])),
                  when=["run"]) for k in range(2)]
    needle = group([box(19.7, 17, 10.3, 20.3, 19, 10.6, "lamp_red")], swing("z", (20, 17, 0), curve(3, [(0, -40), (.8, -52), (1.7, -36), (3, -40)], ease=True)))
    return rig((3, 2, 2), body, glow, bars, flyw, con, head, rotor, arcs, needle,
               puffs((7, 41, 21.5), 38, 7, 5.6, 2.6, "puff", (9, 10)), puffs((2, 14.5, 6), 5, 3, 1.0, 1.1, "puff", (-9, 0)), lamp(44, 2.5, 4))


BEAT = 4.0  # seconds for one board to move one station


def _arm(x, phase, tool):
    """Two-link arm: swings back to its tray, then down to the belt at mid-beat."""
    base, knee, tip = (x, 11, 25), (x, 22, 25), (x, 22, 13)
    c = lambda keys: curve(BEAT, keys, ease=True, phase=phase)
    yaw = swing("y", base, c([(0, 0), (.9, 0), (1.5, 62), (2.0, 62), (2.7, 0), (BEAT, 0)]))
    upper = swing("x", base, c([(0, -6), (.5, -16), (.9, -6), (1.6, -20), (2.0, -20), (2.8, -4), (3.2, -16), (3.7, -16), (BEAT, -6)]))
    lower = swing("x", knee, c([(0, -14), (.5, -31), (.9, -14), (1.6, -30), (2.0, -30), (2.8, -14), (3.2, -31), (3.7, -31), (BEAT, -14)]))
    turret = group([drum("y", (x, 0, 25), 2.8, (8.4, 10), "graphite", sides=12), box(x - 1.8, 10, 23.5, x + 1.8, 13, 26.5, "white")], yaw)
    up = group([box(x - 1.3, 11, 23.9, x + 1.3, 22, 26.1, "white"), box(x - 1.5, 14, 24.3, x + 1.5, 19, 25.7, "cyan", glow=True),
                drum("x", (0, 11, 25), 1.9, (x - 2.2, x + 2.2), "graphite", sides=12)], upper, yaw)
    fore = group([drum("x", (0, 22, 25), 1.8, (x - 2, x + 2), "graphite", sides=12), box(x - 1, 21.1, 13, x + 1, 22.9, 25, "white"),
                  drum("x", (0, 22, 13), 1.4, (x - 1.5, x + 1.5), "graphite", sides=12), box(x - .7, 17.5, 12.3, x + .7, 21, 13.7, "steel"),
                  *tool(x)], lower, upper, yaw)
    return [turret, up, fore]


def _grip(x):
    return [box(x - 1.6, 15.6, 12.4, x - .9, 17.6, 13.6, "graphite"), box(x + .9, 15.6, 12.4, x + 1.6, 17.6, 13.6, "graphite")]


def _torch(x):
    return [drum("y", (x, 0, 13), .7, (15.4, 17.6), "copper", sides=8), box(x - .4, 14.9, 12.6, x + .4, 15.5, 13.4, "cyan", glow=True)]


def assembler():
    """Clean-room cell: boards ride a belt past two arms under a lit canopy. 2 x 2 x 2."""
    body = group([
        box(0, 0, 0, 32, 1.5, 32, "graphite"), box(.5, 1.5, .5, 31.5, 7, 31.5, "white"), box(.3, 5.4, .3, 31.7, 6, 31.7, "cyan", glow=True),
        box(0, 7, 7.4, 32, 8, 18.6, "graphite"), box(0, 8, 7, 32, 9.4, 8, "gray"), box(0, 8, 18, 32, 9.4, 19, "gray"),
        box(.5, 7, 28.5, 31.5, 28, 31.5, "white"), box(3, 11, 28.2, 14, 21, 28.5, "vent_white"),
        box(17, 12, 28.1, 29, 21, 28.5, "screen", glow=True), box(16.4, 11.4, 28.3, 29.6, 21.6, 28.6, "graphite"),
        box(.5, 7, 21, 2.5, 28, 28.5, "gray"), box(29.5, 7, 21, 31.5, 28, 28.5, "gray"),
        box(0, 28, 5, 32, 31, 32, "white"), box(0, 31, 9, 32, 32, 30, "gray"), box(4, 27.6, 8, 28, 28, 19, "light", glow=True),
        box(12, 29, 4.7, 20, 30.2, 5, "cyan", glow=True),
        box(12.5, 7, 22, 19.5, 9, 28, "gray"), box(13, 9, 22.6, 19, 9.6, 27.4, "board"),
    ])
    pitch = 4
    cleats = group([box(x, 7.9, 8.2, x + .8, 8.3, 17.8, "gray") for x in range(1, 29, pitch)],
                   slide((1, 0, 0), curve(1, [(0, 0), (1, pitch - .81)])))
    boards = []
    for stop in range(3):  # west edge -> arm one -> arm two -> east edge
        x0, x1 = (1, 9, 23)[stop], (9, 23, 31)[stop]
        move = curve(BEAT, [(0, 0), (1.0, 0), (2.4, x1 - x0), (BEAT, x1 - x0)], ease=True)
        ends = swell((x0, 8.4, 13), curve(BEAT, [(0, 1), (1.1, 1), (2.2, 1 if stop < 2 else 0), (BEAT, 1 if stop < 2 else 0)])) if stop else \
            swell((x0, 8.4, 13), curve(BEAT, [(0, 0), (1.0, 0), (1.8, 1), (BEAT, 1)]))
        parts = [box(x0 - 3.4, 8.4, 9.6, x0 + 3.4, 9.2, 16.4, "board")]
        if stop >= 1:
            parts.append(box(x0 - 1.4, 9.2, 11.6, x0 + 1.4, 10.4, 14.4, "graphite"))
        if stop >= 2:
            parts += [box(x0 - 2.8, 9.2, 10.2, x0 - 1.8, 11, 15.8, "copper"), box(x0 + 1.8, 9.2, 10.2, x0 + 2.8, 9.9, 15.8, "lamp_green", glow=True)]
        boards.append(group(parts, ends, slide((1, 0, 0), move), when=["run"]))
    return rig((2, 2, 2), body, cleats, boards, _arm(9, 0, _grip), _arm(23, 0.5, _torch), lamp(29.5, 32, 30))


RIGS = {"steam_generator": steam_generator, "assembler": assembler}
BLOCKS = {"assembler_t4": "assembler", "steam_engine_t2": "steam_generator"}
