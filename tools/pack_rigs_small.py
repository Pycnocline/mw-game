"""One-block machines: kiln, crusher and press."""
from pack_rig_kit import (box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin,
                          swell, swing, wheel)


def kiln():
    """Bronze-age kiln: brick body, open firebox, a hand bellows feeding the fire."""
    body = group([
        box(0, 0, 0, 16, 2, 16, "stone"),
        box(0, 2, 2, 3, 11, 13, "brick"), box(9, 2, 2, 12, 11, 13, "brick"),
        box(3, 2, 7, 9, 11, 13, "brick"), box(3, 2, 2, 9, 2.6, 7, "soot"), box(3, 8.8, 2, 9, 11, 7, "brick"),
        box(-0.4, 8.8, 1.6, 12.4, 10, 13.4, "bronze"),
        box(1, 11, 3, 11, 12.5, 12, "brick"), box(2.5, 12.5, 4, 9.5, 13.5, 11, "stone"),
        box(4, 13.5, 5.5, 8, 14, 9.5, "bronze"),
        drum("y", (6, 0, 7.5), 2.2, (13.5, 18), "brick", hollow=1.3, sides=8),
        # crucible on the hearth lip
        box(4.4, 2.6, 1.4, 7.6, 4, 3.8, "graphite"),
        # nozzle and bellows frame
        box(11.5, 4, 6.8, 13, 5, 8.2, "bronze"), box(12.6, 2, 3, 15.8, 3.2, 13, "timber"),
        box(13, 3.2, 3.8, 15.4, 5.4, 12.4, "leather"),
    ])
    fire = group([box(3, 2.6, 6.6, 9, 8.8, 7, "ember", glow=True)], when=["run"])
    dead = group([box(3, 2.6, 6.6, 9, 8.8, 7, "soot"), box(4, 2.6, 5, 8, 3.4, 6.8, "ember")], when=["idle", "fault"])
    melt = group([box(4.9, 3.9, 1.9, 7.1, 4.2, 3.3, "hot", glow=True)], when=["run"])
    flames = [group([box(x, 2.6, 5 - x % 1, x + 1.3, 2.6 + t, 6.3 - x % 1, "fire", glow=True)],
                    swell((x + .6, 3, 6.4), curve(p, [(0, .6), (p * .4, 1.1), (p * .7, .75), (p, .6)], phase=x)),
                    when=["run"]) for x, t, p in ((3.3, 3.4, .7), (4.6, 5, .9), (6.1, 4.2, .75), (7.5, 3.2, .6))]
    board = group([box(12.4, 5.4, 2.6, 16, 6.6, 13.2, "timber"), box(13.6, 6.6, 3, 14.8, 7.4, 6, "bronze")],
                  swing("x", (14, 5.4, 13), curve(2.4, [(0, -2), (1.4, 16), (2.0, -2), (2.4, -2)], ease=True)))
    return rig((1, 1, 1), body, fire, dead, melt, flames, board, puffs((6, 18.5, 7.5), 16, 5, 4, 1.7, "smoke", (2, 3)))


def _roller(z):
    """Toothed discs side by side, each turned a little further than the last."""
    axis = (0, 7.2, z)
    out = [drum("x", axis, 2, (3, 11.5), "cast", sides=10)]
    for n in range(5):
        x = 3.2 + n * 1.7
        out.append(drum("x", axis, 2.5, (x, x + 1), "steel", sides=10))
        out += [box(x + .1, 7.2 + 2.1, z - .55, x + .9, 7.2 + 3.5, z + .55, "bright", turn=("x", 60 * k + 24 * n, axis)) for k in range(6)]
    return out


def crusher():
    """Steam-age crusher: two toothed rollers turn into each other under an open hopper."""
    def tilted(x0, x1, z0, z1, turn):
        return box(x0, 11.5, z0, x1, 16.5, z1, "steel_rivet", turn=turn)
    body = group([
        box(0, 0, 0, 16, 2, 16, "cast"), box(0.5, 2, 0.5, 3, 11, 15.5, "green_rivet"),
        box(11.5, 2, 0.5, 14, 11, 15.5, "green_rivet"), box(3, 2, 12.5, 11.5, 11, 15.5, "green"),
        box(3, 2, 1, 11.5, 3, 12.5, "hazard"), box(3, 9.7, 0.5, 11.5, 11.4, 1.6, "brass"),
        box(0, 11, 0, 14.4, 12, 1.4, "cast_rivet"), box(0, 11, 14.6, 14.4, 12, 16, "cast_rivet"),
        box(0, 11, 1.4, 1.4, 12, 14.6, "cast"), box(13, 11, 1.4, 14.4, 12, 14.6, "cast"),
        # discharge chute
        box(3.4, 2.2, 0, 11.1, 2.8, 3, "bright", turn=("x", -14, (7, 2.5, 3))),
        drum("x", (0, 7.2, 4.3), 1.6, (0, .6), "brass", sides=8), drum("x", (0, 7.2, 9.7), 1.6, (0, .6), "brass", sides=8),
    ])
    hopper = group([tilted(1, 13.4, 1, 1.8, ("x", 18, (7, 11.5, 1.4))), tilted(1, 13.4, 14.2, 15, ("x", -18, (7, 11.5, 14.6))),
                    tilted(.8, 1.6, 1.6, 14.4, ("z", -14, (1.2, 11.5, 8))), tilted(12.8, 13.6, 1.6, 14.4, ("z", 14, (13.2, 11.5, 8)))])
    front = group(_roller(4.3), spin("x", (0, 7.2, 4.3), 2.4))
    back = group(_roller(9.7), spin("x", (0, 7.2, 9.7), -2.4, 22))
    fly = group(wheel("x", (0, 7.2, 4.3), 4.2, (14.4, 15.9), "red", "brass", 6, thick=1.4), spin("x", (0, 7.2, 4.3), 2.4))
    lumps = []
    for n, (x, z, s) in enumerate(((5, 6.4, 1.3), (9, 7.4, 1.5), (7, 7, 1.1), (4.4, 7.8, 1), (10, 6.2, 1.2))):
        phase = 2.4 * n / 5
        c = (x, 13, z)
        lumps.append(group([box(x - s, 13 - s, z - s, x + s, 13 + s, z + s, "ore", turn=("y", 31 * n, c))],
                           swing("x", c, curve(2.4, [(0, 0), (2.4, 90)], phase=phase)),
                           swell(c, curve(2.4, [(0, .2), (.3, 1), (1.9, 1), (2.35, 0), (2.4, 0)], phase=phase)),
                           slide((0, -1, 0), curve(2.4, [(0, -2), (.9, 1), (2.4, 5)], phase=phase)), when=["run"]))
    grit = []
    for n in range(6):
        x, phase = 4 + n * 1.25, 1.2 * n * 5 % 6 / 6
        grit.append(group([box(x, 4.4, 3, x + 1, 5.2, 3.8, "ore")],
                          slide((0, 0, -1), curve(1.2, [(0, 0), (1.2, 4)], phase=phase)),
                          slide((0, -1, 0), curve(1.2, [(0, 0), (.4, 1.2), (1.2, 2.6)], phase=phase)),
                          swell((x, 3, 2), curve(1.2, [(0, 1), (1.1, 1), (1.2, .2)], phase=phase)), when=["run"]))
    return rig((1, 1, 1), body, hopper, front, back, fly, lumps, grit, lamp(12.8, 12, 15.2))


HIT = 1.0  # when the ram meets the work, in a two-second loop


def _stroke(depth, period=2.0):
    return curve(period, [(0, 0), (.75, 0), (HIT, depth), (HIT + .15, depth), (HIT + .55, 0), (period, 0)])


def _work(y, z, w, thin=1.0, thick=2.4, hot="hot"):
    """A billet rides in, is flattened on the hit, then rides out as a plate."""
    ride = curve(2.0, [(0, 9), (.6, 0), (1.45, 0), (2.0, -9)], ease=True)
    c = (8, y, z)
    billet = group([box(8 - w, y, z - w, 8 + w, y + thick, z + w, hot, glow=True)], shown(c, 2.0, 0.25, HIT),
                   slide((1, 0, 0), ride), when=["run"])
    plate = group([box(8 - w * 1.6, y, z - w * 1.4, 8 + w * 1.6, y + thin, z + w * 1.4, "bright")],
                  shown(c, 2.0, HIT, 1.8), slide((1, 0, 0), ride), when=["run"])
    return [billet, plate]


def press():
    """Steam-age power press: polished columns, a slamming ram and a heavy flywheel."""
    body = group([
        box(0, 0, 1, 16, 2.5, 15, "cast_rivet"), box(3, 2.5, 3, 11.5, 5, 12, "steel"),
        box(0.6, 2.5, 6.2, 2.8, 12, 8.8, "bright"), box(11.7, 2.5, 6.2, 13.9, 12, 8.8, "bright"),
        box(0.2, 2.5, 5.4, 3.2, 4, 9.6, "green"), box(11.3, 2.5, 5.4, 14.3, 4, 9.6, "green"),
        box(0, 11.6, 3, 14.4, 15, 12.4, "green_rivet"), box(1.5, 15, 4.5, 13, 16, 11, "cast"),
        box(3.4, 12.2, 2.4, 11, 14.4, 3, "brass"), drum("z", (4.6, 13.3, 0), 1.5, (1.8, 2.6), "brass", "gauge", sides=10),
        box(0, 2.5, 13, 16, 9, 15, "green"), box(0, 2.2, .6, 16, 2.9, 1.4, "hazard"),
    ])
    ram = [group([drum("y", (7.25, 0, 7.5), 1.9, (9.6, 13), "bright", sides=10), box(3.4, 8.3, 4, 11.1, 9.9, 11, "red"),
                  box(4, 7.7, 4.6, 10.5, 8.3, 10.4, "steel")], slide((0, -1, 0), _stroke(1.7)), when=["run", "idle"]),
           group([drum("y", (7.25, 0, 7.5), 1.9, (8.6, 13), "bright", sides=10),
                  box(3.4, 6.6, 4, 11.1, 8.2, 11, "red", turn=("z", 9, (7, 7, 7)))], when=["fault"])]
    fly = group(wheel("x", (0, 10.5, 7.5), 5, (14.5, 15.9), "red", "brass", 6, thick=1.5), spin("x", (0, 10.5, 7.5), 2))
    bad = puffs((9, 15, 7.5), 14, 5, 2.6, 1.8, "smoke", (1, 1), ("fault",), True)
    return rig((1, 1, 1), body, ram, fly, _work(5, 7.5, 1.7), sparks((7.25, 5.6, 6), 2.0, HIT, 6), bad, lamp(2, 16, 10))


def press_bronze():
    """The same press in the bronze age: a stone weight hoisted by a cam and let go."""
    body = group([
        box(0, 0, 0, 16, 2, 16, "stone"), box(3.5, 2, 3.5, 12.5, 4.6, 11.5, "stone"), box(4.5, 4.6, 4.5, 11.5, 5, 10.5, "bronze"),
        box(0.5, 2, 6, 2.8, 16, 9, "timber"), box(13.2, 2, 6, 15.5, 16, 9, "timber"),
        box(0, 14, 5.4, 16, 16, 9.6, "darkwood"), box(0.2, 6, 5.7, 3.1, 7, 9.3, "bronze"), box(12.9, 6, 5.7, 15.8, 7, 9.3, "bronze"),
        box(0.8, 2, 9, 2.5, 9, 10.4, "timber", turn=("x", 24, (1.6, 2, 10))), box(13.5, 2, 9, 15.2, 9, 10.4, "timber", turn=("x", 24, (14, 2, 10))),
    ])
    drop = curve(2.0, [(0, 1.6), (.7, 0), (.85, 0), (HIT, 3), (1.2, 3), (2.0, 1.6)])
    weight = group([box(4, 9.4, 5, 12, 13, 10, "stone"), box(3.7, 10.4, 4.7, 12.3, 11.6, 10.3, "bronze"),
                    box(5, 8.6, 5.6, 11, 9.4, 9.4, "bronze"), box(7.6, 13, 7.2, 8.4, 16, 7.8, "leather")], slide((0, -1, 0), drop))
    return rig((1, 1, 1), body, weight, _work(5, 7.5, 1.7), sparks((8, 5.6, 6), 2.0, HIT, 4))


def press_clean():
    """After the assembly line: a sealed white hydraulic press with a lit work window."""
    body = group([
        box(0, 0, 0, 16, 1, 16, "graphite"), box(0.5, 1, 0.5, 15.5, 4.6, 15.5, "white"), box(0.3, 3.4, 0.3, 15.7, 4, 15.7, "cyan", glow=True),
        box(4, 4.6, 4, 12, 5, 12, "bright"), box(0.5, 4.6, 11.5, 15.5, 11, 15.5, "white"),
        box(0.5, 4.6, 2, 2.6, 11, 11.5, "gray"), box(13.4, 4.6, 2, 15.5, 11, 11.5, "gray"),
        box(0.5, 11, 0.5, 15.5, 15.4, 15.5, "white"), box(2, 15.4, 3, 14, 16, 14, "vent_white"),
        box(2.6, 10.8, 1.5, 13.4, 11, 11, "light", glow=True), box(3, 12, 0.2, 9, 14.6, 0.5, "screen", glow=True),
        box(10.6, 12.4, 0.2, 13.8, 13.2, 0.5, "graphite"),
    ])
    ram = group([drum("y", (8, 0, 7.5), 2.4, (8.6, 13), "bright", sides=12), box(4.2, 7.7, 4.2, 11.8, 9, 10.8, "graphite"),
                 box(4.1, 8.1, 4.1, 11.9, 8.5, 10.9, "cyan", glow=True)], slide((0, -1, 0), _stroke(1.7)))
    return rig((1, 1, 1), body, ram, _work(5, 7.5, 1.7, hot="ingot"))


def press_beyond():
    """The far end of the tree: no columns at all, a ram held up by light."""
    body = group([
        drum("y", (8, 0, 8), 8, (0, 1.6), "graphite", sides=16), drum("y", (8, 0, 8), 7.2, (1.6, 2.2), "violet", glow=True, sides=16),
        drum("y", (8, 0, 8), 6, (2.2, 5), "void", "graphite", sides=8), drum("y", (8, 0, 8), 1, (5, 5.2), "cyan", glow=True, sides=8),
    ])
    beat = _stroke(2.4)
    head = group([drum("y", (8, 0, 8), 4.4, (8.4, 10.4), "void", "graphite", sides=8), drum("y", (8, 0, 8), 4.8, (9, 9.5), "violet", glow=True, sides=8),
                  drum("y", (8, 0, 8), 2, (10.4, 12.6), "graphite", "violet", sides=8)], slide((0, -1, 0), beat))
    def halo(r, y, period, tex):
        ring = [drum("y", (8, 0, 8), r, (y, y + 1), "graphite", hollow=r - 1, sides=16)]
        ring += [box(8 + r - 1.2, y - .3, 7, 8 + r + .3, y + 1.3, 9, tex, turn=("y", 90 * k, (8, 0, 8)), glow=True) for k in range(4)]
        return ring
    bob = slide((0, 1, 0), curve(3, [(0, 0), (1.5, .8), (3, 0)], ease=True))
    a = group(halo(7.6, 7, 0, "cyan"), spin("y", (8, 0, 8), 6), bob)
    b = group(halo(6.4, 13.4, 0, "violet"), spin("y", (8, 0, 8), -4), bob)
    return rig((1, 1, 1), body, head, a, b, _work(5.2, 8, 1.6, hot="cyan"))


RIGS = {"kiln": kiln, "crusher": crusher, "press": press, "press_bronze": press_bronze,
        "press_clean": press_clean, "press_beyond": press_beyond}
BLOCKS = {"crusher": "crusher", "smelting_furnace_t1": "kiln"}
