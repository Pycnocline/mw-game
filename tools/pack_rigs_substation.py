"""Power that fills more than a block: an accumulator rack and the riveted and oil-filled transformers."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, spin, swell, swing
from pack_rigs_chip import cabinet
from pack_rigs_power import bushing, pulse

RUN = ["run"]


def fan(axis, at, radius, face, period, blades=5):
    """A caged cooling fan: the ring stays, the blades turn. `face` is its place along `axis`."""
    i = "xyz".index(axis)
    across = [k for k in range(3) if k != i]
    lo, hi = [0, 0, 0], [0, 0, 0]
    lo[i], hi[i] = face + .4, face + 1
    lo[across[0]], hi[across[0]] = at[across[0]], at[across[0]] + radius * .86
    lo[across[1]], hi[across[1]] = at[across[1]] - radius * .2, at[across[1]] + radius * .2
    ring = group([drum(axis, at, radius, (face, face + 1.6), "graphite", hollow=radius * .88, sides=18)])
    vanes = group([drum(axis, at, radius * .24, (face, face + 1.6), "gray", sides=8), *[box(*lo, *hi, "bright", turn=(axis, 360 / blades * k, at)) for k in range(blades)]], spin(axis, at, period))
    return [ring, vanes]


def fins(x0, x1, y0, y1, z0, z1, step, tex, wide=.8):
    """A radiator: plates side by side along x between two headers."""
    n = int((x1 - x0) / step)
    return [*[box(x0 + step * k, y0, z0, x0 + step * k + wide, y1, z1, tex) for k in range(n)], *[box(x0 - .4, y, z0 + (z1 - z0) * .3, x1 + .2, y + 1.6, z0 + (z1 - z0) * .7, "cast") for y in (y0 + .6, y1 - 2.2)]]


def corona(x, y, z, size, period, phase=0):
    """A short crackle at a live terminal."""
    keys = [(0, 1), (.06, .1), (.14, 1), (.22, 0), (period - .02, 0), (period, 1)]
    return group([box(x - size, y - size, z - size, x + size, y + size, z + size, "cyan", glow=True)], swell((x, y, z), curve(period, keys, phase=phase)), when=RUN)


def accumulator_rack():
    """Two tiers of tall glass cells in a riveted frame, a knife switch thrown on the front board. 3 x 2 x 1."""
    still, glows = [box(0, 0, 1, 48, 1.6, 15.6, "cast_rivet"), box(16.5, 1.6, .8, 31.5, 28, 2.4, "darkwood"), *[box(x, 1.6, z, x + 1.8, 31, z + 1.8, "green_rivet") for x in (.2, 46) for z in (1.6, 13.4)], *[box(x, 1.6, 2.4, x + 1.2, 31, 4, "green_rivet") for x in (15.2, 31.6)], box(0, 15.2, 2, 48, 16.6, 15.4, "timber"), box(0, 30.6, 1.2, 48, 32, 15.6, "cast_rivet"), box(1.8, 1.6, 14.4, 46.2, 30.6, 15.2, "darkwood")], []
    for row, y in enumerate((1.6, 16.6)):
        for k in range(6):
            x = 2.4 + 5 * k + (13.6 if k > 2 else 0) - (0 if k < 3 else 1.4)
            still += [drum("y", (x + 2, 0, 9), 2.3, (y, y + 8), "water", "ceramic", sides=10), *[drum("y", (x + 2, 0, 9), 2.5, (y + h, y + h + .6), "brass", sides=10) for h in (.2, 7.8)], *[drum("y", (x + 1 + 2 * n, 0, 9), .5, (y + 8, y + 10.4), t, sides=6) for n, t in ((0, "copper"), (1, "bright"))], box(x + .6, y + 10.2, 8.6, x + 5.4, y + 10.9, 9.4, "copper")]
            glows.append(pulse([box(x + .8, y + 1.4, 6.2, x + 3.2, y + 7, 6.8, "cyan", glow=True)], (x + 2, y + 1.4, 6.5), 2.4, .3 * k + 1.2 * row, .12))
    still += [drum("z", (24, 23.6, 0), 2.8, (.2, .8), "gauge", sides=14), *[box(18, 5 + 3 * k, .2, 19.4, 6.4 + 3 * k, .8, "brass") for k in range(6)], *[box(x, 8, -.2, x + 1.2, 10, .8, "brass") for x in (20.4, 26.4)], *[box(x, 15, -.2, x + 1.2, 17, .8, "brass") for x in (20.4, 26.4)]]
    blade = group([box(20.6, 9, -.8, 21.4, 16.4, -.2, "copper"), box(26.6, 9, -.8, 27.4, 16.4, -.2, "copper"), box(20.6, 15.4, -1.4, 27.4, 16.4, -.8, "red"), box(23.4, 16, -1.6, 24.6, 19, -.6, "timber")], swing("x", (24, 9, 0), curve(1, [(0, 0), (1, 0)])))
    return rig((3, 2, 1), group(still), blade, glows, lamp(24, 27.6, 3))


def riveted_transformer():
    """A riveted oil tank with ribbed coolers on both ends and a row of tall porcelain. 2 x 3 x 2."""
    still = group([
        *[box(x, 0, 2, x + 3, 2.4, 30, "cast") for x in (6, 23)], *[drum("x", (0, 2, z), 2, (a, a + 2), "steel", sides=12) for a in (4, 26) for z in (6, 26)], box(6, 2.4, 6, 26, 24, 26, "green_rivet"), box(5, 23.4, 5, 27, 25.4, 27, "cast_rivet"), *[box(5.6, y, 5.6, 26.4, y + 1.2, 26.4, "brass") for y in (8, 16)],
        *[box(a, 5, 7 + 2.4 * k, a + 4, 21, 8 + 2.4 * k, "green") for a in (1.2, 26.8) for k in range(8)], *[drum("z", (a, h, 0), 1, (6.4, 25.6), "cast", sides=8) for a in (3.2, 28.8) for h in (5.4, 20.6)],
        *[s for x in (9, 16, 23) for s in bushing(x, 11, 25.4, 42, 2, step=2)], *[s for x in (10, 16, 22) for s in bushing(x, 21, 25.4, 32, 1.4, step=1.6)], box(8.4, 41.4, 10.2, 23.6, 42.4, 11.8, "copper"),
        drum("x", (0, 34, 26), 2.4, (4, 17), "green_rivet", "brass", sides=14), box(9, 25.4, 25, 11, 32, 27, "cast"), box(16.6, 26, 25.4, 17.4, 33.4, 26.2, "copper"), box(11, 10, 4.6, 21, 18, 6, "cast_rivet"), drum("z", (13.6, 14, 0), 2.4, (4, 4.8), "gauge", sides=14), *[box(18, 11.4 + 2 * k, 4, 20.4, 12.4 + 2 * k, 4.6, "brass") for k in range(3)],
    ])
    needle = group([box(13.3, 14, 3.6, 13.9, 16, 4, "red")], swing("z", (13.6, 14, 4), curve(1.8, [(0, -18), (.9, 14), (1.8, -18)], ease=True)), when=RUN)
    return rig((2, 3, 2), still, needle, [corona(x, 43, 11, 1, 1.5, .5 * k) for k, x in enumerate((9, 16, 23))], puffs((4, 34, 26), 3, 2, 2, 1, "puff", (-2, 0)), lamp(24, 25.4, 24.4))


def oil_transformer():
    """An electric-age power transformer: fin banks with fans, conservator, six bushings, a ladder. 6 x 5 x 4."""
    still = [
        box(0, 0, 0, 96, 2, 64, "gray"), box(0, 2, 0, 96, 2.4, 1.4, "hazard"), *[box(16, 2, z, 80, 5, z + 4, "graphite") for z in (18, 44)], box(20, 5, 16, 76, 44, 50, "green"), box(18, 43, 14, 78, 46, 52, "green_rivet"), *[box(x, 6, 15, x + 1.6, 43, 51, "green_rivet") for x in (29, 47.2, 65.4)], *[box(19.4, y, 15.4, 76.6, y + 1.6, 50.6, "green_rivet") for y in (10, 34)],
        *[s for a, b in ((3, 17), (79, 93)) for s in fins(a, b, 9, 40, 14, 50, 2, "gray")], *[drum("x", (0, h, 32), 1.6, (a, a + 6), "bright", sides=10) for a in (16, 76) for h in (12, 38)], *[box(a, 2, z, a + 2, 9, z + 2, "graphite") for a in (3, 14.6, 79, 91) for z in (16, 46)],
        *[s for x in (30, 48, 66) for s in bushing(x, 24, 46, 76, 3.2, "brick", step=2.6)], *[s for x in (32, 48, 64) for s in bushing(x, 42, 46, 60, 2.2, step=2)],
        drum("x", (0, 62, 56), 5, (54, 92), "green", "green_rivet", sides=18), *[box(x, 44, 52, x + 2, 58, 58, "green_rivet") for x in (58, 86)], box(57, 40, 46, 60, 44, 58, "green_rivet"), drum("x", (0, 62, 56), 5.3, (72, 73.4), "brass", sides=18), drum("y", (70, 0, 53), 1, (44, 58), "bright", sides=8), drum("x", (0, 62, 56), 2.4, (92, 92.6), "gauge", sides=12),
        *[box(x, 2, 51.4, x + 1, 46, 52.6, "brass") for x in (22, 29)], *[box(22, 5 + 4 * k, 51.6, 30, 5.8 + 4 * k, 52.4, "brass") for k in range(11)],
        *cabinet(50, 2, 4, 66, 30, 14, "green"), box(52, 18, 3.4, 64, 27, 4.1, "vent"), *[drum("z", (x, 14, 0), 1.6, (3.2, 4), "gauge", sides=12) for x in (54.4, 61.6)], *[drum("y", (x, 0, 12), 1, (2, 16), "graphite", sides=8) for x in (34, 38, 42)], *[box(x - 1, 14, 11, x + 1, 16, 17, "graphite") for x in (34, 38, 42)],
    ]
    fans = [f for a in (6.6, 13.4, 82.6, 89.4) for h in (16, 32) for f in fan("z", (a, h, 0), 3.2, 11.6, .5)]
    arcs = [corona(x, 77, 24, 1.3, 2.1, .7 * k) for k, x in enumerate((30, 48, 66))]
    beads = [pulse([box(x - .8, 46, 41, x + .8, 47, 43, "cyan", glow=True)], (x, 46.5, 42), 1, .33 * k) for k, x in enumerate((32, 48, 64))]
    return rig((6, 5, 4), group(still), fans, arcs, beads, lamp(26, 46, 46))


RIGS = {f.__name__: f for f in (accumulator_rack, riveted_transformer, oil_transformer)}
BLOCKS = {
    "battery_t3": "accumulator_rack", "transformer_t3": "riveted_transformer", "transformer_t4": "oil_transformer",
}
