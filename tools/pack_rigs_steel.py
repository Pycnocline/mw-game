"""One-piece machines of the steel plant: coke oven, blast furnace, converter, strand caster, rolling mill."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, sparks, spin, swell, swing


def _rail(x0, z0, x1, z1, y):
    """Handrail along one straight edge of a deck: two bars on posts."""
    out = [box(x0, y + h, z0, max(x1, x0 + .5), y + h + .5, max(z1, z0 + .5), "hazard") for h in (2.4, 4.4)]
    n = max(1, round(max(x1 - x0, z1 - z0) / 8))
    for i in range(n + 1):
        x, z = x0 + (x1 - x0) * i / n, z0 + (z1 - z0) * i / n
        out.append(box(x - .1, y, z - .1, x + .6, y + 4.9, z + .6, "graphite"))
    return out


def coke_oven():
    """A battery of five ovens; the charging car rides the roof and drops coal. 5 x 3 x 2."""
    mids = [9 + 13 * i for i in range(5)]
    solids = [
        box(0, 0, 0, 80, 3, 32, "cast_rivet"), box(0, 3, 0, 80, 3.6, 1, "hazard"),
        box(2, 3, 7, 68, 31, 30, "brick"), box(1, 31, 5, 69, 34, 31, "stone"),
        # chimney on its plinth
        box(68.5, 3, 12, 79.5, 14, 28, "brick"), drum("y", (74, 0, 20), 4.6, (14, 58), "brick", hollow=3, sides=12),
        drum("y", (74, 0, 20), 5.3, (54, 57), "cast", hollow=3, sides=12), drum("y", (74, 0, 20), 5.2, (32, 34), "cast", hollow=3, sides=12),
        # gas main along the back, on brackets
        drum("x", (0, 41, 27), 3, (3, 68), "copper", "brass", sides=12), drum("y", (66.5, 0, 27), 2, (20, 41), "copper", sides=10),
        # rails of the charging car, front gallery
        box(2, 34, 8, 68, 35, 9.2, "bright"), box(2, 34, 19, 68, 35, 20.2, "bright"),
        box(2, 5, 2, 68, 6, 7, "steel"), *_rail(2, 2, 68, 2, 6),
    ]
    for x in [2.5 + 13 * i for i in range(6)]:
        solids += [box(x - 1.2, 3, 5.4, x + 1.2, 33, 7.2, "cast"), box(x - 1.2, 33, 5.4, x + 1.2, 34.6, 8, "steel_rivet")]
    for x in mids:
        solids += [box(x - 3.6, 7, 6, x + 3.6, 29, 7.1, "cast_rivet"), box(x - 2.6, 8.4, 5.2, x + 2.6, 27.6, 6.1, "graphite"),
                   box(x - 4.4, 12, 4.6, x + 4.4, 13.2, 5.6, "bright"), box(x - 4.4, 23, 4.6, x + 4.4, 24.2, 5.6, "bright"),
                   drum("y", (x, 0, 27), 1.7, (34, 40), "cast", sides=8), drum("y", (x, 0, 14), 2, (34, 34.8), "cast", sides=10)]
    seams = group([s for x in mids for s in (
        box(x - 3.3, 7.6, 5.6, x - 2.8, 28.4, 6.2, "fire", glow=True), box(x + 2.8, 7.6, 5.6, x + 3.3, 28.4, 6.2, "fire", glow=True),
        box(x - 1.4, 15, 5, x + 1.4, 16.2, 5.4, "hot", glow=True))], when=["run"])
    # the car stops over each oven in turn, then rolls home
    stop, keys = 3.0, []
    for i in range(5):
        keys += [(stop * i + (.8 if i else 0), 13 * i), (stop * (i + 1), 13 * i)]
    period = stop * 5 + 3
    roll = slide((1, 0, 0), curve(period, keys + [(period, 0)], ease=True))
    car = group([
        box(3, 36.4, 7, 15, 38, 21, "red"), box(3.6, 38, 8, 14.4, 45, 20, "red"), box(3, 45, 7.4, 15, 46, 20.6, "cast"),
        box(5, 45.4, 9.4, 13, 46.2, 18.6, "soot"), drum("y", (9, 0, 14), 2.2, (34.9, 36.6), "cast", sides=10),
        box(3.2, 39.5, 7.7, 14.8, 41, 8.1, "hazard"),
        *[drum("z", (x, 36, 0), 1.2, (z, z + 1.4), "bright", sides=10) for x in (5, 13) for z in (7.9, 18.9)],
    ], roll)
    return rig((5, 3, 2), group(solids), seams, car, puffs((74, 58, 20), 40, 7, 6.5, 3.4, "smoke", (8, 6)),
               *[puffs((x, 41, 27), 12, 2, 3.2, 1.2, "puff", (2, 0)) for x in mids[::2]], lamp(77, 14, 13))


def blast_furnace():
    """Tapered shaft in a ring of blast pipes; a skip climbs the back and iron runs out of the front. 3 x 4 x 3."""
    c = (24, 0, 25)
    ring = lambda r, a, b, tex, **k: drum("y", c, r, (a, b), tex, sides=16, **k)
    solids = [
        box(0, 0, 0, 48, 3, 48, "cast_rivet"), box(0, 3, 0, 48, 3.6, 1, "hazard"),
        ring(15.5, 3, 13, "cast_rivet"), ring(16.2, 5, 6.4, "steel"), ring(16.2, 10.6, 12, "steel"), ring(14, 13, 17, "brick"),
        ring(16.5, 17, 25, "brick"), ring(17.2, 24, 26, "cast"),
        ring(15.4, 26, 34, "red"), ring(14, 34, 42, "red"), ring(12.6, 42, 50, "red"), ring(11.2, 50, 56, "red"),
        *[ring(r + .5, y, y + 1.2, "cast") for r, y in ((15.4, 33.4), (14, 41.4), (12.6, 49.4))],
        ring(8.6, 56, 60, "cast"), ring(9.4, 59.4, 61, "brass"), ring(5, 61, 66, "cast"), ring(6, 66, 67.4, "brass"),
        # hot blast main around the bosh
        ring(21.6, 18.6, 22.6, "copper", hollow=18.4), ring(22, 20, 21.2, "brass", hollow=18.2),
        drum("x", (0, 20.6, 40), 2, (38, 47.6), "copper", "brass", sides=10),
        # decks
        ring(19.4, 36, 37, "steel", hollow=13), ring(16.6, 51.4, 52.4, "steel", hollow=10.6),
        # gas uptakes meeting over the top, then the downcomer
        *[drum("y", (24 + 9 * s, 0, 25), 1.7, (52, 74), "gray", sides=10) for s in (-1, 1)],
        drum("x", (0, 74, 25), 2, (13, 45), "gray", "cast", sides=10),
        drum("y", (44.4, 0, 25), 2, (6, 74), "gray", sides=10), box(41, 3, 21.6, 47.6, 12, 28.4, "cast_rivet"),
        # bins of the hoist
        box(17, 3, 42, 31, 8, 47.6, "graphite"),
        # tap hole, runner, ladle
        box(20, 3, 3, 28, 6, 12, "brick"), drum("y", (24, 0, 5.4), 4.6, (3, 4), "cast", sides=12),
        box(21, 6, 8.6, 27, 9.6, 10.6, "cast"),
    ]
    for k in range(12):
        a = 30 * k
        solids += [box(23.2, 13.6, 7.4, 24.8, 18.8, 9, "copper", turn=("y", a, c)), box(23.4, 14.2, 8.4, 24.6, 15.4, 12, "bright", turn=("y", a, c))]
    for r, y, n in ((19, 37, 12), (16.2, 52.4, 10)):
        solids += [box(23.7, y, 25 - r, 24.3, y + 4.6, 25.6 - r, "graphite", turn=("y", 360 / n * k, c)) for k in range(n)]
        solids += [ring(r + .2, y + h, y + h + .5, "hazard", hollow=r - .3) for h in (2.2, 4.2)]
    # inclined skip way from the bin to the charging hopper
    foot, head = (24, 6, 46), (24, 66, 31)
    rise, back = head[1] - foot[1], foot[2] - head[2]
    length, lean = math.hypot(rise, back), math.degrees(math.atan2(back, rise))
    solids += [box(x, 6, 46, x + 1, 6 + length, 47.4, "cast", turn=("x", -lean, foot)) for x in (20, 27)]
    solids += [box(20.6, 9 + 6 * i, 46.2, 27.6, 9.8 + 6 * i, 47, "steel", turn=("x", -lean, foot)) for i in range(10)]
    climb = curve(9, [(0, 0), (1.5, 0), (5, length - 4), (6, length - 4), (9, 0)], ease=True)
    skip = group([box(21.2, 7, 42.6, 26.8, 13, 46.2, "bright", turn=("x", -lean, foot)), box(21.8, 12.4, 43, 26.2, 13.8, 45.8, "ore", turn=("x", -lean, foot))],
                 slide((0, rise / length, -back / length), climb))
    glow = group([
        *[box(23.5, 14.4, 8, 24.5, 15.2, 8.5, "hot", glow=True, turn=("y", 30 * k, c)) for k in range(12)],
        box(22.6, 6, 1.6, 25.4, 6.6, 10.8, "hot", glow=True), box(22.8, 6.2, 8.2, 25.2, 8.4, 8.8, "fire", glow=True),
        box(22.8, 3.4, .9, 25.2, 6.6, 1.7, "hot", glow=True),
    ], when=["run"])
    flare = group([drum("y", (24, 0, 25), 3.2, (67.4, 69), "fire", sides=8, glow=True)],
                  swell((24, 67.4, 25), curve(.8, [(0, .8), (.3, 1.15), (.55, .9), (.8, .8)])), when=["run"])
    return rig((3, 4, 3), group(solids), skip, glow, flare, puffs((24, 70, 25), 34, 7, 5.5, 3.4, "smoke", (8, 5)),
               sparks((24, 7, 8), 1.4, .1, 6, count=7), lamp(4, 3, 5))


def converter():
    """A pear-shaped vessel on trunnions: oxygen is blown in from above, then it tips and pours. 3 x 4 x 2."""
    hub, loop = (24, 30, 18), 14.0  # trunnion axis, seconds per heat
    solids = [
        box(0, 0, 0, 48, 2.6, 32, "cast_rivet"), box(0, 2.6, 0, 48, 3.2, 1, "hazard"),
        *[s for x in (1, 40) for s in (box(x, 2.6, 10, x + 7, 26, 26, "green_rivet"), box(x + .6, 26, 12, x + 6.4, 35, 24, "green"),
                                       box(x - .4, 24.6, 9, x + 7.4, 26.2, 27, "cast"))],
        drum("x", (0, 30, 18), 5.6, (.4, 3), "brass", "gauge", sides=14), drum("x", (0, 30, 18), 5.6, (45, 47.6), "brass", sides=14),
        # portal carrying hood and lance
        *[box(x, 35, z, x + 3, 60, z + 3, "cast") for x in (2, 43) for z in (12, 25)],
        box(1, 58, 10, 47, 61, 29, "cast_rivet"), *_rail(1, 10, 46, 10, 61),
        box(14, 51, 11, 34, 58, 26, "steel_rivet"), box(12.6, 50, 9.6, 35.4, 51.6, 27.4, "copper"),
        drum("y", (38.5, 0, 25), 3.4, (61, 78), "cast", hollow=2.2, sides=12), drum("y", (38.5, 0, 25), 4, (75, 77), "steel", hollow=2.2, sides=12),
        box(8, 61, 14, 13, 70, 22, "gray"), drum("z", (18, 68, 0), 2.4, (15, 21), "coil", "brass", sides=10),
        # ladle on its rails
        box(12, 2.6, 1.4, 36, 3.4, 2.4, "bright"), box(12, 2.6, 9.6, 36, 3.4, 10.6, "bright"),
        drum("y", (24, 0, 6), 5.4, (4, 12), "cast_rivet", hollow=4.4, sides=14), drum("y", (24, 0, 6), 5.9, (10.4, 12), "steel", hollow=4.4, sides=14),
        drum("y", (24, 0, 6), 4.6, (4, 5), "brick", sides=14),
    ]
    at = (24, 0, 18)
    tilt = swing("x", hub, curve(loop, [(0, 0), (7.5, 0), (9, -96), (10, -112), (11.5, -112), (13.2, 0), (loop, 0)], ease=True))
    vessel = group([
        drum("y", at, 8, (15, 18), "cast", sides=16), drum("y", at, 11.4, (18, 21), "steel", sides=16), drum("y", at, 13, (21, 36), "red", "cast", sides=16),
        drum("y", at, 11, (36, 39), "steel", "cast", hollow=6.8, sides=16), drum("y", at, 9, (39, 44), "cast", "brick", hollow=6, sides=16),
        drum("y", at, 13.7, (27.4, 32.6), "cast_rivet", sides=16), drum("y", at, 9.6, (43, 44.6), "steel", "brick", hollow=6, sides=16),
        drum("x", (0, 30, 18), 3.4, (3, 45), "bright", sides=12),
    ], tilt)
    melt = group([drum("y", at, 6.4, (36, 41), "hot", sides=12, glow=True)], tilt, when=["run"])
    blow = curve(loop, [(0, 14), (1.2, 0), (6.6, 0), (7.5, 14), (loop, 14)], ease=True)
    lance = group([drum("y", at, 1, (43, 68), "copper", sides=8), drum("y", at, 1.5, (66, 70), "brass", sides=8)], slide((0, 1, 0), blow))
    phase = lambda a, b, on=1: curve(loop, [(0, 0), (a, 0), (a + .3, on), (b - .3, on), (b, 0), (loop, 0)])
    flame = [group([box(24 - w, 44, 18 - w, 24 + w, 44 + h, 18 + w, t, glow=True, turn=("y", 45 * i, at))],
                   spin("y", at, 1.1 + .7 * i), swell((24, 44, 18), phase(1.2, 6.8)), when=["run"])
             for i, (w, h, t) in enumerate(((3.6, 5, "fire"), (2.6, 7, "hot")))]
    pour = group([box(23, 9, .8, 25, 27, 2.4, "hot", glow=True)], swell((24, 9, 1.6), phase(9.8, 11.8)), when=["run"])
    bath = group([drum("y", (24, 0, 6), 4.4, (5, 9.6), "hot", sides=12, glow=True)],
                 swell((24, 5, 6), curve(loop, [(0, .9), (4, .9), (5, 0), (10, 0), (11.6, .9), (loop, .9)])), when=["run"])
    burst = [s for k in range(4) for s in sparks((24, 46, 18), loop, 1.6 + 1.3 * k, 13, count=8, life=.8, up=5)]
    return rig((3, 4, 2), group(solids), vessel, melt, lance, flame, pour, bath, burst,
               puffs((38.5, 78, 25), 36, 7, 5, 3.2, "smoke", (8, 5)), lamp(4, 35, 9))


def _roller(x, y, r, z0, z1, period, tex="bright"):
    """A roller across the line with a painted key, so that its turning shows."""
    return group([drum("z", (x, y, 0), r, (z0, z1), tex, "cast", sides=10), box(x - r - .1, y - .4, z0 + 1, x + r + .1, y + .4, z1 - 1, "graphite")],
                 spin("z", (x, y, 0), period))


def strand_caster():
    """Steel runs from the ladle through a mould and bends, still glowing, into a flat strand. 5 x 4 x 2."""
    top, bend, z0, z1 = (15, 37), 25, 9, 23  # where the strand leaves the mould, bend radius, strand edges
    mid = (top[0] + bend, top[1])
    flat = mid[1] - bend
    solids = [
        box(0, 0, 0, 80, 2.6, 32, "cast_rivet"), box(0, 2.6, 0, 80, 3.2, 1, "hazard"),
        # tower
        *[box(x, 2.6, z, x + 3, 45, z + 3, "green_rivet") for x in (1, 30) for z in (3, 26)],
        box(0, 43, 2, 34, 45, 30, "steel"), *_rail(0, 2, 33.4, 2, 45), *_rail(33.4, 2, 33.4, 29.4, 45),
        # mould and tundish
        box(9.5, 37, 6.5, 20.5, 43, 25.5, "copper"), box(8.8, 41, 6, 21.2, 42.4, 26, "brass"),
        box(5, 46.4, 7, 28, 51, 25, "cast_rivet"), box(4.4, 50, 6.4, 28.6, 51.4, 25.6, "brick"), box(13, 43, 14, 17, 46.6, 18, "ceramic"),
        # ladle in its cradle
        drum("y", (17, 0, 16), 8, (54, 65), "red", "brick", hollow=6.6, sides=16), drum("y", (17, 0, 16), 8.8, (62.6, 65), "cast", hollow=6.6, sides=16),
        drum("y", (17, 0, 16), 8.8, (56, 57.6), "cast", hollow=6.6, sides=16), drum("y", (17, 0, 16), 7, (54, 55), "cast", sides=16),
        drum("y", (17, 0, 16), 1, (51, 54), "ceramic", sides=8),
        box(27, 45, 13, 32, 60, 19, "green_rivet"), box(24, 57.6, 7, 31, 60, 25, "green"),
        # pulpit over the outlet end
        box(60, 24, 20, 78, 25.4, 31.6, "steel"), box(61, 25.4, 21, 77, 36, 31, "gray"), box(62, 28, 20.6, 76, 33.4, 21.2, "screen", glow=True),
        box(60, 36, 20, 78, 37.4, 32, "green"), *[box(x, 2.6, 27, x + 2, 24, 29, "cast") for x in (62, 74)],
        # side frames of the outlet table
        box(38, 2.6, 5.4, 80, 9, 7.4, "cast"), box(38, 2.6, 24.6, 58, 9, 26.6, "cast"), box(58, 2.6, 24.6, 80, 9, 26.6, "cast"),
        drum("x", (0, 5, 29.4), 1.3, (6, 60), "copper", "brass", sides=8),
    ]
    steps, hot, rollers = 9, [], []
    for i in range(steps):
        a = math.radians(90 * (i + .5) / steps)
        x, y = mid[0] - bend * math.cos(a), mid[1] - bend * math.sin(a)
        deg, half = math.degrees(a), bend * math.radians(90 / steps) / 2 + .35
        tile = "hot" if i < 4 else "dull"
        hot.append(box(x - 1.6, y - half, z0, x + 1.6, y + half, z1, tile, glow=True, turn=("z", deg, (x, y, 0))))
        for side in (-1, 1):
            r = bend + side * 3.5
            rx, ry = mid[0] - r * math.cos(a), mid[1] - r * math.sin(a)
            rollers.append(_roller(rx, ry, 1.7, 7.4, 24.6, 2.4 * side))
        if i % 2 == 0:
            for z in (5, 25.4):
                solids.append(box(x - 6, y - 1.2, z, x + 6, y + 1.2, z + 1.6, "green", turn=("z", deg, (x, y, 0))))
    solids += [box(21, 2.6, z, 24, 17, z + 1.6, "cast") for z in (5, 25.4)]
    rollers += [_roller(x, flat - 3.4, 1.7, 7.4, 24.6, 2.4) for x in range(42, 80, 5)]
    rollers += [_roller(x, flat + 3.4, 1.7, 7.4, 24.6, -2.4) for x in (42, 47)]
    hot += [box(39.6, flat - 1.6, z0, 56, flat + 1.6, z1, "dull", glow=True), box(9.8, 50.8, 9, 25.2, 51.6, 23, "hot", glow=True),
            drum("y", (17, 0, 16), 6.6, (60, 63.4), "hot", sides=14, glow=True)]
    # the torch cuts a slab off, which then runs out
    beat = 5.0
    slab = group([box(56, flat - 1.6, z0, 67, flat + 1.6, z1, "dull", glow=True)],
                 slide((1, 0, 0), curve(beat, [(0, 0), (2.4, 0), (4.6, 13), (beat, 13)], ease=True)),
                 swell((61.5, flat, 16), curve(beat, [(0, 0), (.3, 1), (4.5, 1), (beat, 0)])), when=["run"])
    gantry = [box(54.6, 9, 5.4, 57.4, 22, 7.4, "steel"), box(54.6, 9, 24.6, 57.4, 22, 26.6, "steel"), box(54.6, 20, 5.4, 57.4, 22.4, 26.6, "hazard")]
    torch = group([box(54.8, 17, 9, 57.2, 21, 11, "brass"), drum("y", (56, 0, 10), .7, (14.6, 17), "copper", sides=8)],
                  slide((0, 0, 1), curve(beat, [(0, 0), (.4, 0), (2.2, 12), (3, 12), (beat, 0)], ease=True)))
    fire = group([box(55.7, 13.4, 9.7, 56.3, 14.8, 10.3, "cyan", glow=True)],
                 slide((0, 0, 1), curve(beat, [(0, 0), (.4, 0), (2.2, 12), (3, 12), (beat, 0)], ease=True)), when=["run"])
    steam = [p for x, y in ((27, 24), (36, 17)) for p in puffs((x, y, 16), 20, 4, 3.4, 2.4, "puff", (4, 0))]
    return rig((5, 4, 2), group(solids + gantry), group(hot, when=["run"]), rollers, slab, torch, fire, steam, lamp(4, 45, 28))


def rolling_mill():
    """Two four-high stands squeeze a glowing slab into plate on a driven table. 5 x 2 x 2."""
    line, solids, moving = 15, [], []
    solids += [box(0, 0, 0, 80, 2.4, 32, "cast_rivet"), box(0, 2.4, 0, 80, 3, 1, "hazard"),
               box(0, 2.4, 5, 80, 13, 7, "cast"), box(0, 2.4, 21, 80, 13, 23, "cast")]
    for x in (4, 10, 38, 44, 64, 70, 76):
        moving.append(_roller(x, line - 3.4, 1.9, 7, 21, -1.6))
    for i, x in enumerate((24, 54)):
        gap = (1.3, .7)[i]
        for z in (3, 19):  # each housing is a closed frame with the roll chocks in its window
            solids += [box(x - 8, 2.4, z, x - 4.6, 31, z + 5, "green_rivet"), box(x + 4.6, 2.4, z, x + 8, 31, z + 5, "green_rivet"),
                       box(x - 8, 30, z, x + 8, 34, z + 5, "green"), box(x - 4.6, 20.6, z + .8, x + 4.6, 27, z + 4.2, "steel_rivet"),
                       box(x - 4.6, 3, z + .8, x + 4.6, 10, z + 4.2, "steel_rivet"), drum("y", (x, 0, z + 2.5), 2, (34, 38), "brass", sides=10),
                       drum("y", (x, 0, z + 2.5), 1.1, (27, 30), "bright", sides=8)]
        solids += [box(x - 3, 35, 7, x + 3, 37.4, 20, "cast"), box(x - 6, 2.4, 26, x + 6, 11, 31.6, "gray"), box(x - 6, 14, 26, x + 6, 23, 31.6, "gray"),
                   box(x - 4, 16, 25.8, x + 4, 21, 26.2, "vent")]
        for side in (-1, 1):
            work, back = line + side * (gap + 2.6), line + side * (gap + 8.4)
            moving += [_roller(x, work, 2.6, 7, 20, side * 1.2), _roller(x, back, 3.6, 8, 19, -side * 1.7, "steel"),
                       group([drum("z", (x, work, 0), 1.2, (20, 27), "brass", sides=6)], spin("z", (x, work, 0), side * 1.2))]
    strip = lambda x0, x1, h, t: box(x0, line - h, 8.6, x1, line + h, 18.6, t, glow=True)
    beat = 4.0
    slab = group([strip(0, 14, 1.5, "hot")], slide((1, 0, 0), curve(beat, [(0, 0), (beat, 9)])),
                 swell((7, line, 13.6), curve(beat, [(0, 0), (.4, 1), (beat - .1, 1), (beat, 1)])), when=["run"])
    plate = group([strip(62, 72, .6, "dull")], slide((1, 0, 0), curve(beat, [(0, 0), (.6, 0), (beat, 8)], ease=True)),
                  swell((67, line, 13.6), curve(beat, [(0, 0), (.4, 1), (beat - .4, 1), (beat, 0)])), when=["run"])
    still = group([strip(22, 54, 1, "hot"), strip(54, 63, .6, "dull")], when=["run"])
    shear = group([box(62, 17.6, 7, 63.4, 24, 20.4, "bright")], slide((0, 1, 0), curve(beat, [(0, 0), (.15, -2), (.5, 0), (beat, 0)])))
    solids += [box(61, 13, 5, 64.4, 28, 7, "red"), box(61, 13, 20.4, 64.4, 28, 22.4, "red"), box(61, 26, 5, 64.4, 29, 22.4, "red")]
    mist = [p for x in (33, 46) for p in puffs((x, 17, 13.6), 14, 3, 2.6, 1.6, "puff", (3, 0))]
    return rig((5, 2, 2), group(solids), moving, slab, still, plate, shear, mist,
               sparks((29, 16, 13.6), 1.0, .05, 6, count=6), lamp(77, 2.4, 28))


RIGS = {"coke_oven": coke_oven, "blast_furnace": blast_furnace, "converter": converter, "strand_caster": strand_caster, "rolling_mill": rolling_mill}
BLOCKS = {
    "steel_coke_oven_t3": "coke_oven", "steel_blast_furnace_t3": "blast_furnace", "steel_converter_t3": "converter",
    "steel_strand_caster_t3": "strand_caster", "steel_rolling_mill_t3": "rolling_mill",
}
GAPS = {"strand_caster": [(2, 3, 0), (2, 3, 1), (3, 2, 0), (3, 3, 0), (3, 3, 1), (4, 1, 0), (4, 2, 0), (4, 3, 0), (4, 3, 1)]}
