"""Full-size machines of the car plant that build parts and finish vehicles: engine line, tyre press,
dashboard line and the three final assembly lines. Vehicles travel from west to east, nose first."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin
from pack_rigs_car import body, track
from pack_rigs_chip import RUN, cabinet, console


def tyre(x, y, z, r=6.5, w=4):
    return [drum("z", (x, y, 0), r, (z - w / 2, z + w / 2), "graphite", sides=18), drum("z", (x, y, 0), r * .55, (z - w / 2 - .4, z + w / 2 + .4), "bright", sides=12)]


def motor(x, y, z):
    """An engine block with its pulley and cylinder heads, about 14 long."""
    return [box(x - 7, y, z - 5, x + 7, y + 7, z + 5, "cast"), box(x - 6, y + 7, z - 4.6, x + 6, y + 10, z - .6, "steel_rivet"), box(x - 6, y + 7, z + .6, x + 6, y + 10, z + 4.6, "steel_rivet"),
            drum("x", (0, y + 3.6, z), 2.6, (x + 7, x + 9), "copper", sides=14), *[drum("y", (x - 4 + 4 * n, 0, z), 1, (y + 10, y + 11.4), "copper", sides=8) for n in range(3)]]


def engine_line():
    """Engine blocks ride a pallet belt under two drivers and past a test stand. 12 x 5 x 5."""
    z, y, t = 40, 20, 4.0
    solids = [box(0, 0, 0, 192, 3, 80, "graphite"), *cabinet(4, 3, 64, 188, 44, 78), *[box(x, 24, 63.4, x + 13, 34, 64.1, "screen", glow=True) for x in (16, 76, 136)], box(4, 3, z - 10, 188, y - 2, z + 10, "gray"),
              box(4, y - 2, z - 11, 188, y, z + 11, "graphite", up="belt"), box(4, y - 1, z - 11.6, 188, y + 1, z - 10.6, "lamp_amber"),
              *[box(x, 3, s, x + 4, 66, s + 4, "white") for x in (50, 118) for s in (18, 58)], *[box(x, 62, 18, x + 4, 68, 62, "white") for x in (50, 118)], box(46, 68, 36, 126, 72, 46, "gray"),
              box(146, 3, 18, 188, 60, 21, "white"), box(146, 60, 18, 188, 64, 64, "white"), box(152, 34, 17.4, 182, 54, 18.2, "screen", glow=True), *console(8, 28, 26), box(6, 3, 26, 21, 24, 29, "gray"),
              drum("x", (0, 74, 50), 3, (120, 180), "steel", sides=12)]
    line = group([s for x in range(16, 160, 24) for s in [box(x - 9, y, z - 8, x + 9, y + 1.6, z + 8, "steel"), *motor(x, y + 1.6, z)]], slide((1, 0, 0), curve(t, [(0, 0), (2.8, 0), (t, 24)], ease=True)))
    heads = []
    for k, x in enumerate((64, 112)):
        dip = slide((0, 1, 0), curve(t, [(0, 0), (.6, 0), (1.1, -16), (2, -16), (2.5, 0), (t, 0)], ease=True))
        heads += [group([box(x - 6, 54, z - 6, x + 6, 62, z + 6, "lamp_amber"), drum("y", (x, 0, z), 3, (60, 76), "bright", sides=10)], dip),
                  group([drum("y", (x, 0, z), 2, (47, 54), "bright", sides=6), box(x - 2.6, 47, z - .6, x + 2.6, 49, z + .6, "graphite")], spin("y", (x, 50, z), .4), dip, when=RUN)]
    return rig((12, 5, 5), group(solids), line, heads, puffs((178, 76, 50), 3, 3, 3, 2.4, "smoke", (6, 0)), lamp(150, 64, 24))


def tyre_press():
    """Two clamshell moulds cure tyres in steam; a rack of finished wheels beside them. 8 x 5 x 5."""
    solids = [box(0, 0, 0, 128, 3, 80, "graphite"), box(84, 3, 20, 88, 72, 24, "gray"), box(84, 3, 60, 88, 72, 64, "gray"), box(122, 3, 20, 126, 72, 24, "gray"), box(122, 3, 60, 126, 72, 64, "gray"),
              *[box(84, h, 20, 126, h + 2, 64, "steel") for h in (6, 28, 50, 70)], *cabinet(4, 3, 66, 80, 40, 78), *console(60, 26, 10), box(58, 3, 10, 73, 22, 14, "gray")]
    lids, glow = [], []
    for k, x in enumerate((22, 60)):
        solids += [drum("y", (x, 0, 40), 16, (3, 22), "green", sides=22), drum("y", (x, 0, 40), 13, (22, 24), "bright", sides=22), box(x - 3, 3, 56, x + 3, 74, 62, "green_rivet"), box(x - 3, 68, 36, x + 3, 74, 62, "green_rivet"),
                   drum("y", (x + 10, 0, 60), 1.6, (3, 56), "copper", sides=8)]
        lift = slide((0, 1, 0), curve(8, [(0, 0), (5, 0), (6, 24), (7, 24), (8, 0)], ease=True, phase=4 * k))
        lids.append(group([drum("y", (x, 0, 40), 16, (25, 38), "green", "graphite", sides=22), drum("y", (x, 0, 40), 4, (38, 50), "bright", sides=12)], lift))
        glow.append(group([drum("y", (x, 0, 40), 14.4, (24, 25), "ember", sides=22, glow=True)], shown((x, 24, 40), 8, 0, 5, phase=4 * k), when=RUN))
        glow += puffs((x, 26, 26), 14, 4, 4, 3, "puff", (3, 0))
    wheels = group([s for h in (8, 30, 52) for n in range(3) for s in tyre(92.5 + 12.4 * n, h + 6.2, 34, 6) + tyre(92.5 + 12.4 * n, h + 6.2, 50, 6)])
    return rig((8, 5, 5), group(solids), lids, glow, wheels, lamp(22, 74, 48))


def dashboard(x, y, z):
    return [box(x - 5, y, z - 11, x + 3, y + 6, z + 11, "graphite"), box(x - 5.4, y + 2, z - 8, x - 4.8, y + 5, z - 1, "screen", glow=True), drum("x", (0, y + 4, z + 5), 3.6, (x - 8, x - 7), "graphite", hollow=2.6, sides=14),
            box(x - 7.4, y + 3.4, z + 4.4, x - 5, y + 4.6, z + 5.6, "steel"), box(x + 3, y + 1, z - 6, x + 6, y + 5, z + 6, "board")]


def dash_line():
    """Dashboards and batteries are fitted together on benches under a light bar. 9 x 4 x 4."""
    z, y, t = 34, 18, 5.0
    solids = [box(0, 0, 0, 144, 3, 64, "graphite"), box(4, 3, z - 13, 140, y - 2, z + 13, "white"), box(4, y - 2, z - 14, 140, y, z + 14, "graphite", up="belt"),
              *[box(x, 3, 52, x + 3, 60, 55, "gray") for x in (4, 70, 137)], box(4, 56, 24, 140, 60, 55, "gray"), box(10, 54, 30, 134, 56, 36, "light", glow=True), box(4, 26, 52, 140, 28, 62, "steel"), box(4, 40, 52, 140, 42, 62, "steel"),
              *[box(8 + 13 * n, 28, 53, 18 + 13 * n, 36, 61, ("lamp_amber", "cyan", "gray")[n % 3]) for n in range(10)], *[box(8 + 13 * n, 42, 53, 18 + 13 * n, 49, 61, ("board", "graphite")[n % 2]) for n in range(10)], *console(120, 28, 14), box(118, 3, 14, 133, 24, 20, "gray")]
    line = group([s for x in range(16, 120, 26) for s in dashboard(x, y, z)], slide((1, 0, 0), curve(t, [(0, 0), (3.6, 0), (t, 26)], ease=True)))
    hands = [group([box(x - 1.4, 34, z - 1.4, x + 1.4, 54, z + 1.4, "bright"), box(x - 4, 30, z - 4, x + 4, 34, z + 4, "lamp_amber")],
                   slide((0, 1, 0), curve(t, [(0, 8), (1, 8), (1.5, 0), (2.6, 0), (3.2, 8), (t, 8)], ease=True))) for x in (42, 94)]
    return rig((9, 4, 4), group(solids), line, hands, lamp(8, 60, 40))


# What each vehicle is made of, in the order the line adds it. A part is (solids, how far above it starts).
def _axles(x, y, z, xs, r=6.5, w=15):
    return [s for a in xs for side in (-w, w) for s in tyre(x + a, y + r, z + side, r)]


def car_parts(x, y, z):
    frame = [box(x - 28, y + 5, z - 8, x + 28, y + 7, z + 8, "steel_rivet"), *[box(x + a - 1, y + 5, z - 13, x + a + 1, y + 7, z + 13, "graphite") for a in (-19, 19)]]
    glass = [box(x + 12.4, y + 19, z - 11.6, x + 13.8, y + 28, z + 11.6, "graphite"), box(x - 19.8, y + 19, z - 11.6, x - 18.6, y + 28, z + 11.6, "graphite"),
             *[box(a, y + 19, s, b, y + 28, s + .8, "graphite") for s in (z - 13.4, z + 12.6) for a, b in ((x - 18, x - 2), (x, x + 12))], *[box(x + 29.6, y + 13, z + s - 2, x + 30.6, y + 16, z + s + 2, "light", glow=True) for s in (-9, 9)]]
    return [frame, motor(x + 20, y + 7.2, z), dashboard(x + 8, y + 11, z), body(x, y + 7, z, "white", "red"), glass, _axles(x, y, z, (-19, 19))]


def truck_parts(x, y, z):
    frame = [box(x - 44, y + 7, z - 7, x + 42, y + 10, z - 4, "steel_rivet"), box(x - 44, y + 7, z + 4, x + 42, y + 10, z + 7, "steel_rivet"), *[box(x + a, y + 7, z - 13, x + a + 2, y + 9, z + 13, "graphite") for a in (-34, -18, 27)]]
    cab = [box(x + 16, y + 10, z - 15, x + 44, y + 22, z + 15, "white"), box(x + 16, y + 34, z - 15, x + 40, y + 37, z + 15, "green"), box(x + 16, y + 22, z - 15, x + 18, y + 34, z + 15, "white"),
           *[box(a, y + 22, s, a + 2, y + 34, s + 2, "white") for a in (x + 27, x + 38) for s in (z - 15, z + 13)], box(x + 44, y + 11, z - 13, x + 45.4, y + 15, z + 13, "graphite"), *[box(x + 44, y + 16, z + s - 2, x + 45, y + 19, z + s + 2, "light", glow=True) for s in (-11, 11)]]
    glass = [box(x + 38.6, y + 22, z - 13, x + 39.8, y + 34, z + 13, "graphite"), *[box(x + 18, y + 22, s, x + 38, y + 34, s + .8, "graphite") for s in (z - 14.4, z + 13.6)]]
    bed = [box(x - 45, y + 10, z - 15, x + 13, y + 12, z + 15, "green"), *[box(x - 45, y + 12, s, x + 13, y + 24, s + 1.6, "green_rivet") for s in (z - 15, z + 13.4)], box(x - 45, y + 12, z - 13, x - 43.4, y + 24, z + 13, "green_rivet"), box(x + 11.4, y + 12, z - 13, x + 13, y + 28, z + 13, "green_rivet")]
    return [frame, motor(x + 30, y + 10.2, z), dashboard(x + 30, y + 22, z), cab, glass + bed, _axles(x, y, z, (-33, -17, 28), 8, 16)]


def digger_parts(x, y, z):
    frame = [box(x - 36, y + 8, z - 10, x + 36, y + 13, z + 10, "steel_rivet"), *[box(x + a, y + 7, z - 13, x + a + 3, y + 10, z + 13, "graphite") for a in (-27, -2, 23)]]
    hull = [box(x - 38, y + 13, z - 15, x - 8, y + 31, z + 15, "lamp_amber"), box(x - 34, y + 17, z - 15.6, x - 14, y + 26, z - 15, "vent"), box(x - 8, y + 13, z - 15, x + 16, y + 17, z + 2, "lamp_amber"),
            *[box(a, y + 17, s, a + 2, y + 39, s + 2, "lamp_amber") for a in (x - 8, x + 12) for s in (z - 15, z)], box(x - 9, y + 39, z - 16, x + 15, y + 41, z + 3, "graphite"), drum("y", (x - 30, 0, z + 8), 2, (y + 31, y + 40), "steel", "soot", sides=10)]
    glass = [box(x + 12.4, y + 18, z - 13, x + 13.4, y + 39, z, "cyan"), box(x - 6, y + 18, z - 14.4, x + 12, y + 39, z - 13.6, "graphite")]
    boom = [box(x + 6, y + 15, z + 5, x + 40, y + 20, z + 11, "lamp_amber", turn=("z", 24, (x + 6, y + 17, z))), box(x + 36, y + 10, z + 5.6, x + 40, y + 34, z + 10.4, "lamp_amber"), box(x + 36, y + 4, z - 4, x + 48, y + 12, z + 15, "graphite"),
            *[box(x + 48, y + 4, z - 3 + 5 * n, x + 51, y + 5.4, z - 1 + 5 * n, "bright") for n in range(4)]]
    return [frame, motor(x - 24, y + 13.2, z), dashboard(x + 6, y + 19, z - 7), hull, glass + boom, _axles(x, y, z, (-26, 0, 25), 8, 16)]


def final_line(parts, size, pitch, tall):
    """Six stations on one moving line; at each a hoist lowers the next part onto the vehicle."""
    w, h, d = (n * 16 for n in size)
    z, y, t = 58, 12, 8.0
    first = (w - pitch * 5) / 2
    stops = [first + pitch * k for k in range(6)]
    rail = h - 14
    solids = [box(0, 0, 0, w, 3, d, "gray"), box(0, 3, 26, w, 3.3, 28, "hazard"), box(2, 3, z - 11, w - 2, y - 2, z + 11, "graphite"), box(2, y - 2, z - 20, w - 2, y, z + 20, "graphite", up="belt"),
              *cabinet(4, 3, d - 14, w - 4, 34, d - 2), *[box(x, rail, 20, x + 5, h - 6, d - 12, "white") for x in (4, w / 2 - 2, w - 9)], *[box(x, 3, d - 18, x + 5, rail, d - 13, "white") for x in (4, w / 2 - 2, w - 9)],
              *[box(x, 3, 20, x + 5, rail, 25, "white") for x in (4, w - 9)], box(0, h - 6, z - 4, w, h - 1, z + 4, "lamp_amber"), *[box(8, rail - 3, s, w - 8, rail - 1, s + 5, "light", glow=True) for s in (32, 84)], box(0, rail - 1, 33, w, rail + 2, 36, "gray"), box(0, rail - 1, 85, w, rail + 2, 88, "gray"),
              *console(12, 26, 10), box(10, 3, 10, 25, 22, 14, "gray")]
    for n, x in enumerate(stops):
        solids += [box(x - 16, 16, d - 14.6, x + 2, 28, d - 13.9, "screen", glow=True), box(x - 14, 34, d - 13, x + 14, 44, d - 4, ("steel", "cast", "graphite", "white", "gray", "graphite")[n]), box(x - .6, h - 6.4, z - 5, x + .6, h - .6, z + 5, "graphite")]
    moving = []
    for k, x in enumerate(stops):
        have = parts(x, y, z)
        came = stops[k - 1] - x if k else -pitch
        ride = slide((1, 0, 0), curve(t, [(0, came), (2.4, 0), (t, 0)], ease=True))
        if k:
            moving.append(group([s for part in have[:k] for s in part], ride, when=RUN))
        drop = slide((0, 1, 0), curve(t, [(0, tall), (3.2, tall), (5.6, 0), (t, 0)], ease=True))
        moving.append(group(have[k], shown((x, y + 14, z), t, 2.6, t), drop, when=RUN))
        moving.append(group([box(x - 9, y + 46, z - 1, x + 9, y + 48, z + 1, "lamp_amber"), box(x - 1, y + 48, z - 1, x + 1, h - 6 + 0, z + 1, "graphite")],
                            slide((0, 1, 0), curve(t, [(0, 0), (3.2, 0), (5.6, -tall * .5), (6.6, 0), (t, 0)], ease=True))))
        moving.append(group([s for part in have[:k + 1] for s in part], when=["idle", "fault"]))
    return rig(size, group(solids), moving, lamp(w / 2, h - 6, 24))


RIGS = {"car_engine_line": engine_line, "car_tyre_press": tyre_press, "car_dash_line": dash_line,
        "car_final": lambda: final_line(car_parts, (26, 6, 8), 68, 24), "truck_final": lambda: final_line(truck_parts, (36, 7, 8), 95, 26),
        "digger_final": lambda: final_line(digger_parts, (36, 7, 8), 95, 24)}
BLOCKS = {
    "car_engine_line_t4": "car_engine_line", "car_tyre_press_t4": "car_tyre_press", "car_dash_line_t4": "car_dash_line",
    "car_final_t4": "car_final", "truck_final_t4": "truck_final", "digger_final_t4": "digger_final",
}
CELLS = "shape"
