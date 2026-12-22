"""Late-age plate works: whole structures the player walks into, built from visible parts."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin, swell, swing

RUN = ["run"]


Z0, Z1, LINE = 12, 28, 17  # the strip runs along x between Z0 and Z1 at this height
MID = (Z0 + Z1) / 2
STANDS = ((22, 1.2), (37, .89), (52, .71))  # where each stand sits and how long its rolls take to turn


def _furnace():
    return [
        box(0, 1.6, 7, 13, 13, 33, "white"), box(0, 13, 7, 13, 22, 10, "white"), box(0, 13, 30, 13, 22, 33, "white"), box(0, 22, 6, 13.6, 29, 34, "white"),
        box(12.6, 13.4, 10, 13.4, 14.6, 30, "graphite"), box(1, 29, 9, 12, 31, 31, "vent_white"), box(0, 24, 5.6, 13.8, 25, 34.4, "cyan", glow=True),
        box(2, 4, 6.6, 11, 11, 7, "graphite"), box(3, 5, 6.4, 10, 10, 6.7, "vent"), box(0, 14, 10, .6, 21, 30, "ember", glow=True),
    ]


def _stand(n):
    """One rolling stand: open housings, four rolls, its own drive towards the bridge."""
    x, speed = STANDS[n]
    still = [
        *[box(x + side - 1.8, 1.6, z, x + side + 1.8, 34, z + 3.6, "white") for side in (-4.2, 4.2) for z in (Z0 - 6, Z1 + 2.4)],
        *[box(x - 2.4, a, z, x + 2.4, b, z + 3.4, "gray") for a, b in ((1.6, 5), (31, 34)) for z in (Z0 - 5.8, Z1 + 2.5)],
        *[box(x + side - .5, 6, Z0 - 6.3, x + side + .5, 30, Z0 - 6, "cyan", glow=True) for side in (-4.2, 4.2)],
        box(x - 6, 34, Z0 - 7, x + 6, 38, Z1 + 7, "white"), box(x - 6.2, 35.4, Z0 - 7.2, x + 6.2, 36.2, Z1 + 7.2, "cyan", glow=True), box(x - 3, 38, MID - 6, x + 3, 40, MID + 6, "vent_white"),
        box(x - 4.4, 1.6, 41.6, x + 4.4, 6, 56, "graphite"), drum("z", (x, 11, 0), 5, (42, 55), "gray", "vent_white", sides=14), drum("z", (x, 11, 0), 5.3, (47, 48.4), "cyan", glow=True, sides=14),
    ]
    moving = []
    for y, r, way in ((LINE - 3.6, 3, 1), (LINE + 4.6 - .5 * n, 3, -1), (LINE - 9.6, 3, -1), (LINE + 11 - .5 * n, 3.4, 1)):
        at = (x, y, 0)
        moving.append(group([drum("z", at, r, (Z0, Z1), "bright", "steel", sides=16), drum("z", at, r * .5, (Z0 - 6.6, Z1 + 6), "steel", "cyan", sides=10),
                             box(x - .5, y + r - .3, Z0 + .2, x + .5, y + r + .12, Z1 - .2, "graphite")], spin("z", at, way * speed * r / 3)))
    at = (x, 11, 0)
    moving.append(group([drum("z", at, 1.4, (33.8, 42.4), "bright", "graphite", sides=8), box(x - 2, 9, 35, x + 2, 13, 36.6, "graphite")], spin("z", at, speed)))
    return still, moving + puffs((x + 6, LINE + 3, Z0 + 3), 26, 3, 2.4, 1.5, "puff", (2, 6))


def _coiler(x):
    """Winds the strip: the coil grows, is taken away, and starts again."""
    hub = (x + 8.5, 12.4, MID)
    still = [box(x, 1.6, 8, x + 17, 5, 32, "white"), *[box(x + 3, 5, z, x + 14, 24, z + 3, "white") for z in (30,)],
             box(x + 5, 5, 7, x + 12, 15, 9.4, "white"), box(x + 4.6, 9, 6.7, x + 12.4, 9.8, 7, "cyan", glow=True)]
    coil = [drum("z", hub, r, (Z0 + 2, Z1 - 2), "dull" if r > 7 else "bright", "thread", hollow=r - 1.2, sides=16, glow=r > 7) for r in (3.4, 5, 6.6, 8.2)]
    grow = swell(hub, curve(12, [(0, .45), (10.4, 1), (11.4, 1), (11.5, .45), (12, .45)]))
    return still, [group(coil + [box(hub[0] - .5, 12.4, Z0 + 1.6, hub[0] + .5, 20.4, Z0 + 2, "graphite")], spin("z", hub, -1.6), grow, when=RUN),
                   group([drum("z", hub, 2, (6, 34), "steel", "graphite", sides=10)], spin("z", hub, -1.6))]


def _bridge():
    """Glazed control room on legs behind the line, reached by a stair."""
    return [
        *[box(x, 1.6, z, x + 3, 25, z + 3, "gray") for x in (18, 58) for z in (43, 58)], box(14, 25, 40, 65, 27, 63, "graphite"),
        box(14, 27, 61, 65, 41, 63, "white"), box(14, 27, 40, 16, 41, 63, "white"), box(63, 27, 40, 65, 41, 63, "white"),
        box(12.6, 41, 38, 66.4, 44, 64, "white"), box(12.4, 42, 37.7, 66.6, 42.8, 38, "cyan", glow=True), box(20, 40.6, 42, 60, 41, 58, "light", glow=True),
        *[box(x, 27, 40, x + 1.2, 41, 41.2, "graphite") for x in (26, 38.5, 51)], box(16, 27, 40, 63, 30, 41.4, "white"),
        *[box(x, 30.4, 58, x + 9, 38, 58.6, "screen", glow=True) for x in (18, 29, 41, 52)], box(17, 27, 53, 62, 31, 57, "gray"),
        *[box(69, 1.6 + 2.55 * k, 40 + 2.2 * k, 76, 3 + 2.55 * k, 43 + 2.2 * k, "gray") for k in range(10)],
        *[box(x, 1.6, 40 + 2.2 * k, x + 1, 4 + 2.55 * k, 42.2 + 2.2 * k, "white") for x in (68, 76) for k in range(10)],
        box(65, 25, 59, 77, 27, 63.6, "graphite"),
    ]


def information(stands=3, bridge=True):
    """A tandem line: furnace, one to three stands in step, a coiler and a control bridge. 5 x 3 x 4."""
    end = 18 + 15 * stands
    cells = math.ceil((end + 17) / 16)
    wide = 16 * cells if stands < 3 else 80
    still = [box(0, 0, 0, wide, 1.6, 64, "graphite"), box(0, 1.6, 0, wide, 2.2, 1.4, "hazard"), box(0, 1.6, 36, wide, 2, 37, "cyan", glow=True), *_furnace(),
             *[box(13, 10, z, end - 1, 13, z + 1.4, "gray") for z in (Z0 - 2, Z1 + .6)],
             box(16, 2.2, 38, end - 1, 4, 41, "gray"), drum("x", (0, 6, 38.4), 1.2, (16, end - 1), "copper", sides=8), drum("x", (0, 9, 38.4), 1.2, (16, end - 1), "bright", sides=8)]
    moving = []
    for body, parts in [_stand(n) for n in range(stands)] + [_coiler(end)]:
        still += body
        moving += parts
    # the strip: thinner and cooler after every stand
    stops = [10, *[x for x, _ in STANDS[:stands]], end + 8.5]
    high = (3, 2.1, 1.4, .8)
    moving.append(group([box(stops[k], LINE - .6, Z0 + 2, stops[k + 1], LINE - .6 + high[k], Z1 - 2, "hot" if k < 2 else "dull", glow=True) for k in range(stands + 1)], when=RUN))
    # scale marks riding the strip show how it speeds up as it thins
    times, level = [0], []
    for k in range(stands + 1):
        times.append(times[-1] + (stops[k + 1] - stops[k]) * high[k])
    pace = 4 / times[-1]
    times = [t * pace for t in times]
    for k in range(stands + 1):
        level += [(times[k] + (.01 if k else 0), high[k] - .8), (times[k + 1], high[k] - .8)]
    marks = 2 * stands
    for k in range(marks):
        phase = 4 * k / marks
        moving.append(group([box(0, LINE + .1, Z0 + 2.2, 1.2, LINE + .3, Z1 - 2.2, "soot")], slide((0, 1, 0), curve(4, level, phase=phase)),
                            slide((1, 0, 0), curve(4, list(zip(times, stops)), phase=phase)), when=RUN))
    if bridge:
        still += _bridge()
    return rig((cells, 3, 4), group(still), moving, lamp(6, 31, 12))


def _arm(angle, phase, centre):
    """A forge arm standing on the ring: reaches in, taps the work, leans back."""
    cx, cz = centre
    x = cx - 27
    foot, elbow, wrist = (x, 13, cz), (x, 35, cz), (x + 17, 35, cz)
    about = swing("y", (cx, 0, cz), curve(12, [(0, angle), (12, angle)]))
    beat = lambda keys: curve(3, keys, ease=True, phase=phase)
    lift = swing("z", foot, beat([(0, 10), (1, 12), (1.5, -8), (1.8, -8), (3, 10)]))
    bend = swing("z", elbow, beat([(0, -4), (1, 2), (1.5, -30), (1.8, -30), (3, -4)]))
    base = group([drum("y", (x, 0, cz), 5, (7.4, 10), "graphite", sides=12), drum("y", (x, 0, cz), 4.2, (10, 11), "cyan", sides=12, glow=True), box(x - 3, 11, cz - 3, x + 3, 15, cz + 3, "white")], about)
    upper = group([box(x - 2.2, 13, cz - 2.4, x + 2.2, 35, cz + 2.4, "white"), box(x - 2.5, 18, cz - 1, x + 2.5, 31, cz + 1, "cyan", glow=True),
                   drum("z", foot, 3, (cz - 3.4, cz + 3.4), "graphite", sides=12)], lift, about)
    fore = group([drum("z", elbow, 3, (cz - 3.2, cz + 3.2), "graphite", sides=12), box(x, 33, cz - 1.8, x + 17, 37, cz + 1.8, "white"), box(x + 4, 36.8, cz - .8, x + 14, 37.4, cz + .8, "cyan", glow=True),
                  drum("z", wrist, 2.2, (cz - 2.4, cz + 2.4), "graphite", sides=10), box(x + 15.6, 27, cz - 1.4, x + 18.4, 34, cz + 1.4, "steel"),
                  box(x + 14.8, 25.4, cz - 2.2, x + 19.2, 27, cz + 2.2, "graphite"), box(x + 15.4, 24.8, cz - 1.6, x + 18.6, 25.4, cz + 1.6, "lamp_amber", glow=True)], bend, lift, about)
    return [base, upper, fore]


def intelligent():
    """A self-running forge: four arms share one floating billet under a halo of light. 5 x 5 x 5."""
    c = (40, 40)
    at = (40, 23, 40)
    ring = lambda r, y0, y1, tex, hollow, **k: drum("y", (40, 0, 40), r, (y0, y1), tex, hollow=hollow, sides=32, **k)
    still = [
        ring(39.5, 0, 2, "graphite", 0), ring(38, 2, 5, "white", 18), ring(38.4, 3.2, 3.9, "cyan", 37, glow=True), ring(35, 5, 7.4, "white", 19), ring(18.6, 2, 4.4, "cyan", 17.4, glow=True),
        drum("y", (40, 0, 40), 10, (2, 6), "graphite", sides=16), drum("y", (40, 0, 40), 7, (6, 9), "white", "graphite", sides=16), drum("y", (40, 0, 40), 4, (9, 9.6), "cyan", glow=True, sides=16),
        # upper halo carried by four ribs
        ring(33, 66, 71, "white", 25), ring(33.4, 68, 69, "cyan", 32.6, glow=True), ring(27, 65.4, 66, "light", 25.4, glow=True), ring(25, 69, 70.4, "graphite", 21),
    ]
    for k in range(4):
        turn = lambda deg, pivot: ("y", 45 + 90 * k, (40, 0, 40))
        for y0, y1, off, wide in ((2, 14, 34.6, 3.6), (14, 32, 35.6, 2.6), (32, 54, 35.8, 2.2), (54, 63, 34.6, 2.6), (63, 68, 32.6, 3.4)):
            still.append(box(40 + off - wide, y0, 37, 40 + off + wide, y1 + .5, 43, "white", turn=turn(0, 0)))
            still.append(box(40 + off - wide - .3, y0 + 1, 39.4, 40 + off + wide + .3, y1, 40.6, "graphite", turn=turn(0, 0)))
        still.append(box(72.8, 18, 38.8, 73.4, 50, 41.2, "cyan", turn=turn(0, 0), glow=True))
    moving = []
    for k in range(4):
        moving += _arm(90 * k, .75 * k, c)
    # the billet floats and is worked round after round into a wide plate
    hover = slide((0, 1, 0), curve(3, [(0, 0), (1.5, .9), (3, 0)], ease=True))
    for a, b, wide, high, tex in ((0, 3, 4, 3.4, "hot"), (3, 6, 5.2, 2.4, "hot"), (6, 9, 6.4, 1.6, "dull"), (9, 12, 7.6, 1, "bright")):
        moving.append(group([box(40 - wide, 23 - high, 40 - wide, 40 + wide, 23, 40 + wide, tex, glow=tex != "bright")], spin("y", at, 6), shown(at, 12, a, b), hover, when=RUN))
    moving.append(group([box(39.3, 9.6, 39.3, 40.7, 19, 40.7, "cyan", glow=True)], swell((40, 9.6, 40), curve(.6, [(0, .9), (.3, 1), (.6, .9)])), when=RUN))
    # scanning gimbal under the halo and an upper lens
    gimbal = [drum("y", (40, 0, 40), 15, (52, 54), "graphite", hollow=13, sides=24)] + [box(52.4, 51, 38, 56, 55, 42, "white", turn=("y", 120 * k, (40, 0, 40))) for k in range(3)]
    gimbal += [box(53.4, 50.4, 39, 55, 51, 41, "lamp_amber", turn=("y", 120 * k, (40, 0, 40)), glow=True) for k in range(3)]
    moving.append(group(gimbal, spin("y", (40, 53, 40), 9), slide((0, 1, 0), curve(6, [(0, 0), (3, 5), (6, 0)], ease=True))))
    # carrier drones circling with finished plates
    for k in range(3):
        d = [box(66, 57, 37, 72, 59.4, 43, "white"), box(65.6, 57.8, 38.6, 72.4, 58.4, 41.4, "cyan", glow=True), box(66.4, 54.4, 37.4, 71.6, 55, 42.6, "bright"), box(68.4, 55, 39.4, 69.6, 57, 40.6, "graphite")]
        d += [drum("y", (x, 0, z), 1.8, (59, 59.8), "graphite", hollow=1.1, sides=8) for x in (65.6, 72.4) for z in (36.6, 43.4)]
        moving.append(group(d, slide((0, 1, 0), curve(4, [(0, 0), (2, 2), (4, 0)], ease=True, phase=k)), spin("y", (40, 0, 40), -14, 120 * k)))
    panel = [box(24 + 9 * k, 40, 11, 32 + 9 * k, 46 + 2 * (k % 2), 11.3, "screen", glow=True) for k in range(4)]
    moving.append(group(panel, slide((0, 1, 0), curve(5, [(0, 0), (2.5, 1), (5, 0)], ease=True))))
    return rig((5, 5, 5), group(still), moving)


def transcendent():
    """Matter pressed by folded space: nested rings turn about a bound star, nothing touches. 7 x 7 x 7."""
    c = (56, 58, 56)
    cx, cy, cz = c
    bob = lambda t, d, phase=0: slide((0, 1, 0), curve(t, [(0, 0), (t / 2, d), (t, 0)], ease=True, phase=phase))
    moving = []
    # stepped anvils above and below, points inward, floating off the ground
    def anvil(sign):
        out = []
        for k, (gap, tall, r) in enumerate(((17, 4, 5), (22, 5, 10), (28.4, 6, 16), (36, 7, 23))):
            a, b = cy + sign * gap, cy + sign * (gap + tall)
            lo, hi = min(a, b), max(a, b)
            out.append(drum("y", (cx, 0, cz), r, (lo, hi), "void", "graphite", sides=8))
            out.append(drum("y", (cx, 0, cz), r + .5, (lo + tall * .4, lo + tall * .4 + .9), "violet", glow=True, sides=8))
        return out
    press = curve(6, [(0, 0), (3.4, 0), (3.8, 6), (4.4, 6), (5.6, 0), (6, 0)])
    moving.append(group(anvil(1), slide((0, -1, 0), press)))
    moving.append(group(anvil(-1), slide((0, 1, 0), press)))
    for k in range(4):  # ground anchors, the only parts at rest
        moving.append(group([box(cx + 42, 0, cz - 5, cx + 54, 3, cz + 5, "graphite", turn=("y", 45 + 90 * k, c)), box(cx + 45, 3, cz - 2.4, cx + 51, 11, cz + 2.4, "void", turn=("y", 45 + 90 * k, c)),
                             box(cx + 46.6, 11, cz - .9, cx + 48.4, 12.4, cz + .9, "cyan", turn=("y", 45 + 90 * k, c), glow=True)]))
    # three nested rings, each tilted and turning at its own pace
    def studs(r, count, tex, size):
        return [box(cx + r - size, cy - size, cz - size * 1.6, cx + r + size * .8, cy + size, cz + size * 1.6, "void", turn=("y", 360 * k / count, c)) for k in range(count)] + \
               [box(cx + r - size - .5, cy - size * .3, cz - size * .5, cx + r + size * .8 + .4, cy + size * .3, cz + size * .5, tex, turn=("y", 360 * k / count, c), glow=True) for k in range(count)]
    for r, wide, thick, tex, count, tilt, period in ((53, 6, 4, "violet", 8, 14, 24), (44, 5, 3.4, "cyan", 6, 62, 16), (35, 4, 3, "violet", 6, -58, -11)):
        ring = [drum("y", c, r, (cy - wide / 2, cy + wide / 2), "graphite", hollow=r - thick, sides=32), drum("y", c, r + .4, (cy - .6, cy + .6), tex, hollow=r - 1, sides=32, glow=True)]
        hold = swing("x", c, curve(12, [(0, tilt), (12, tilt)]))
        moving.append(group(ring + studs(r, count, tex, 3 if r > 50 else 2.4), spin("y", c, period / 2), hold, spin("y", c, period * 2.5)))
    # the bound star: three crossed cubes, pulsing, squeezed on the beat
    squeeze = swell(c, curve(6, [(0, .8), (1.5, 1), (3.4, 1.15), (3.8, .5), (4.4, .5), (5.4, .85), (6, .8)]))
    for r, tex, period in ((6.4, "cyan", 5), (6, "light", -7), (5.6, "cyan", 9)):
        cube = box(cx - r, cy - r, cz - r, cx + r, cy + r, cz + r, tex, turn=("z", 45 if period > 5 else 20, c), glow=True)
        moving.append(group([cube], spin("y", c, period), spin("x", c, period * 1.4), squeeze, when=RUN))
    moving.append(group([box(cx - 4, cy - 4, cz - 4, cx + 4, cy + 4, cz + 4, "graphite", turn=("z", 45, c))], spin("y", c, 20), when=["idle", "fault"]))
    # a finished sheet unfolds from the star as eight tiles and drifts out
    for k in range(8):
        tile = box(cx - 2.6, cy - .4, cz - 2.6, cx + 2.6, cy + .4, cz + 2.6, "bright", turn=("y", 45 * k, c))
        a = math.tau * k / 8
        moving.append(group([tile], swell(c, curve(6, [(0, 1), (2, 1), (2.6, 0), (3.99, 0), (4, .5), (6, 1)])),
                            slide((math.cos(a), 0, math.sin(a)), curve(6, [(0, 16), (2.6, 27), (3.99, 27), (4, 0), (6, 16)])), when=RUN))
    # monoliths keeping station outside the rings, linked to the core by thin light
    for k in range(6):
        x = cx + 47
        slab = [box(x, cy - 15, cz - 3.4, x + 4, cy + 15, cz + 3.4, "void"), box(x - .4, cy - 11, cz - .7, x + 4.4, cy + 11, cz + .7, "violet", glow=True), box(x - .6, cy - 15.6, cz - 3.9, x + 4.6, cy - 13, cz + 3.9, "graphite"), box(x - .6, cy + 13, cz - 3.9, x + 4.6, cy + 15.6, cz + 3.9, "graphite")]
        moving.append(group(slab, bob(5, 5, k * 1.7), spin("y", c, -40, 60 * k)))
    beam = [box(cx - .7, 0.2, cz - .7, cx + .7, cy - 44, cz + .7, "cyan", glow=True)]
    still = group([drum("y", (cx, 0, cz), 26, (0, 1.4), "graphite", sides=24), drum("y", (cx, 0, cz), 22, (1.4, 1.8), "violet", hollow=20.8, sides=24, glow=True), drum("y", (cx, 0, cz), 9, (1.4, 3.4), "void", "graphite", sides=8)])
    moving.append(group(beam, when=RUN))
    return rig((7, 7, 7), still, moving)


RIGS = {"plate_information": information, "plate_information_1": lambda: information(1, False), "plate_information_2": lambda: information(2, False), "plate_intelligent": intelligent, "plate_transcendent": transcendent}
