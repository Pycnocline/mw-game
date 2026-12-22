"""Machines the player assembles from visible parts: the lathe grows with its bed."""
from pack_rig_kit import box, curve, drum, group, lamp, rig, shown, slide, spin, swell, wheel


def _head():
    """Headstock, first cell: gearbox, belt wheel and three-jaw chuck."""
    axis = (0, 19, 8)
    still = group([
        box(0, 0, 0, 16, 4, 16, "cast_rivet"), box(0.5, 4, 1, 15.5, 11, 15, "green"), box(0, 11, 1.5, 13, 27, 14.5, "green_rivet"),
        box(1.5, 27, 3, 11.5, 28.5, 13, "cast"), box(2, 22.5, .9, 7, 25.5, 1.5, "brass"), box(1, 5, .5, 15, 10, 1, "vent"),
        drum("x", axis, 3.6, (13, 14.4), "brass", sides=12),
        *[box(8 + 2.2 * k, 13.5, 0, 9 + 2.2 * k, 16.5, 1.5, "bright", turn=("z", 14 * (k - .5), (8.5 + 2.2 * k, 13.5, 0))) for k in range(2)],
        *[drum("z", (8.5 + 2.2 * k, 17, 0), .9, (-.2, 1.2), "red", sides=8) for k in range(2)],
        drum("z", (4, 17, 0), 2.2, (.6, 1.6), "brass", "gauge", sides=12),
    ])
    chuck = [drum("x", axis, 5.2, (14.4, 18), "steel", "steel", sides=16)]
    chuck += [box(18, 20.6, 7, 19.6, 23.4, 9, "bright", turn=("x", 120 * k, axis)) for k in range(3)]
    return still, chuck, axis


def _bed(n):
    """One bed cell: ribbed casting, two polished ways and a chip tray."""
    x = 16 * n
    return group([
        box(x, 0, 2, x + 16, 2, 14, "cast"), box(x + 1.5, 2, 3, x + 5, 5, 13, "cast_rivet"), box(x + 11, 2, 3, x + 14.5, 5, 13, "cast_rivet"),
        box(x, 5, 2, x + 16, 11, 14, "green"), box(x + 2, 6.2, 1.5, x + 14, 9.8, 2, "green_rivet"),
        box(x, 11, 2, x + 16, 12.2, 4.6, "bright"), box(x, 11, 11.4, x + 16, 12.2, 14, "bright"),
        box(x, 11, 4.6, x + 16, 11.4, 11.4, "soot"), box(x + 5, 2, 1, x + 11, 2.8, 15, "steel"),
    ])


def _tail(n, axis):
    x = 16 * n
    still = group([
        box(x + 3, 12.2, 2.5, x + 15, 14, 13.5, "cast"), box(x + 4, 14, 4, x + 14, 23.5, 12, "green_rivet"),
        drum("x", axis, 2.6, (x + 1, x + 4), "bright", sides=12), drum("x", axis, 1.4, (x - 1.5, x + 1), "steel", sides=8),
        box(x + 7, 23.5, 7, x + 8.4, 26.5, 8.4, "brass"),
    ])
    hand = group(wheel("x", axis, 3.6, (x + 14.6, x + 15.8), "red", "bright", 4, hub=1.2, thick=1.2, sides=12), spin("x", axis, 6))
    return still, hand


def _carriage(start, travel, period, phase, axis, radius):
    """Saddle and tool post crossing the bed, throwing hot chips while it cuts."""
    cut = curve(period, [(0, 0), (period * .8, travel), (period * .84, travel), (period * .97, 0), (period, 0)], phase=phase)
    move = slide((1, 0, 0), cut)
    x, tip = start, axis[2] - radius
    saddle = group([
        box(x - 5, 12.2, 1, x + 5, 14, 15, "steel_rivet"), box(x - 5, 5.5, .2, x + 5, 12.2, 1.6, "green"),
        box(x - 3, 14, 1, x + 3, 16.6, 6, "cast"), box(x - 2, 16.6, 1.2, x + 2, 19.8, 4.4, "red"),
        box(x - .6, 18.2, 3.6, x + .6, 19.4, tip + .3, "bright"), box(x - .8, 19.8, 2, x + .8, 21.6, 3.6, "brass"),
        # coolant hose
        box(x + 3, 14, 11.8, x + 4, 25, 12.8, "copper"), box(x + 1, 24, 7.4, x + 4, 25, 12.8, "copper"), box(x + .6, 22.8, 7.4, x + 1.6, 24.4, 8.4, "brass"),
    ], move)
    hand = group(wheel("z", (x - 1.5, 9, 0), 2.6, (-1.2, -.1), "bright", "red", 4, hub=.9, thick=1, sides=12), spin("z", (x - 1.5, 9, 0), 3), move)
    chips = []
    for k in range(7):
        c, loop = (x, axis[1] + .4, tip - .2), .7
        ph = loop * k / 7
        side = (k * 5 % 7 - 3) * 1.1
        chips.append(group([box(c[0] - .45, c[1] - .45, c[2] - .45, c[0] + .45, c[1] + .45, c[2] + .45, "spark" if k % 2 else "hot", glow=True)],
                           swell(c, curve(loop, [(0, 1), (.5, .8), (loop, 0)], phase=ph)),
                           slide((side / 6, 0, -1), curve(loop, [(0, 0), (loop, 6)], phase=ph)),
                           slide((0, 1, 0), curve(loop, [(0, 0), (.2, 2.4), (loop, -6)], phase=ph)),
                           shown(c, period, 0, period * .8, phase), move, when=["run"]))
    return [saddle, hand, chips]


def lathe(beds, carriages=1, steady=False, tank=False):
    """`beds` cells of bed between headstock and tailstock; extras hang on the bed."""
    still, chuck, axis = _head()
    end = 16 * (beds + 1)
    cells = beds + 2
    # the work: a stepped shaft held between chuck and centre
    shaft = [drum("x", axis, 2.6, (18, end - 1), "copper", "steel", sides=12)]
    x, k = 26, 0
    while x + 7 < end - 4:
        shaft.append(drum("x", axis, 3.3 if k % 2 else 3.7, (x, x + 7), "bronze" if k % 2 else "brass", "steel", sides=12))
        x, k = x + 12, k + 1
    shaft.append(box(18.2, 21.2, 7.4, end - 2, 21.9, 8.6, "bronze"))  # keyway, so the turning shows
    turning = group(chuck, spin("x", axis, .8))
    work = group(shaft, spin("x", axis, .8), when=["run", "idle"])
    screw = group([drum("x", (0, 7.2, .9), .8, (15, end + 6), "thread", sides=8), box(15, 7, .2, end + 6, 7.5, .5, "cast")], spin("x", (0, 7.2, .9), 1.6))
    parts = [still, turning, work, screw, *[_bed(n) for n in range(1, beds + 2)], *_tail(beds + 1, axis)]
    belt = group(wheel("x", (0, 19, 8), 6.5, (-2.2, -.2), "red", "brass", 6, hub=2, thick=2, sides=16), spin("x", (0, 19, 8), .8))
    parts.append(belt)
    span = (end - 4 - 28) / carriages
    for c in range(carriages):
        parts += _carriage(27 + c * span, span - (12 if carriages > 1 else 6), 7, c * 3.2, axis, 3.7)
    if steady:
        mid = 16 * (beds // 2 + 1) + 6
        parts.append(group([box(mid, 12.2, 3, mid + 2, 14.5, 13, "cast"), drum("x", axis, 7, (mid, mid + 2), "red", hollow=5, sides=12)]
                           + [box(mid + .4, 19 + 3, 7.4, mid + 1.6, 19 + 6, 8.6, "brass", turn=("x", 120 * n, axis)) for n in range(3)]))
    if tank:
        x = end - 14
        parts.append(group([box(x, 0, 14.5, x + 12, 10, 16, "steel_rivet"), box(x + 2, 10, 14.6, x + 5, 12, 16, "copper")]))
    parts.append(lamp(6, 28.5, 8))
    return rig((cells, 2, 1), *parts)


RIGS = {"lathe_short": lambda: lathe(2), "lathe_long": lambda: lathe(6, 2, True, True),
        **{f"lathe_{n}": lambda n=n: lathe(n, 2 if n > 3 else 1, n > 4) for n in (1, 3, 4, 5)}}
BLOCKS = {"lathe_t3": "lathe_1"}
