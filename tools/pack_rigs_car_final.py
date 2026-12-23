"""Work stations of the car plant that build parts and finish vehicles: engine stand, tyre mould, dashboard bench
and a final assembly station for each of the three vehicles."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin
from pack_rigs_car import body
from pack_rigs_chip import RUN


def tyre(x, y, z, r=6.5, w=4):
    return [drum("z", (x, y, 0), r, (z - w / 2, z + w / 2), "graphite", sides=18), drum("z", (x, y, 0), r * .55, (z - w / 2 - .4, z + w / 2 + .4), "bright", sides=12)]


def motor(x, y, z):
    """An engine block with its pulley and cylinder heads, about 14 long."""
    return [box(x - 7, y, z - 5, x + 7, y + 7, z + 5, "cast"), box(x - 6, y + 7, z - 4.6, x + 6, y + 10, z - .6, "steel_rivet"), box(x - 6, y + 7, z + .6, x + 6, y + 10, z + 4.6, "steel_rivet"),
            drum("x", (0, y + 3.6, z), 2.6, (x + 7, x + 9), "copper", sides=14), *[drum("y", (x - 4 + 4 * n, 0, z), 1, (y + 10, y + 11.4), "copper", sides=8) for n in range(3)]]


def engine_stand():
    """Engine blocks ride a pallet belt under a driver and past a test screen. 6 x 5 x 5."""
    z, y, t = 40, 20, 4.0
    solids = [box(0, 0, 0, 96, 3, 80, "graphite"), box(0, 3, z - 10, 96, y - 2, z + 10, "gray"), box(0, y - 2, z - 11, 96, y, z + 11, "graphite", up="belt"), box(0, y - 1, z - 11.6, 96, y + 1, z - 10.6, "lamp_amber"),
              *[box(46, 3, s, 50, 66, s + 4, "white") for s in (18, 58)], box(46, 62, 18, 50, 68, 62, "white"), box(20, 68, 36, 76, 72, 46, "gray"), box(4, 3, 66, 92, 38, 78, "gray"),
              box(10, 20, 65.4, 40, 34, 66.2, "screen", glow=True), *[box(54 + 13 * n, 24, 64, 64 + 13 * n, 34, 66, ("steel", "cast", "copper")[n]) for n in range(3)], drum("x", (0, 74, 70), 3, (0, 96), "steel", sides=12)]
    line = group([s for x in (12, 36, 60) for s in [box(x - 9, y, z - 8, x + 9, y + 1.6, z + 8, "steel"), *motor(x, y + 1.6, z)]], slide((1, 0, 0), curve(t, [(0, 0), (2.8, 0), (t, 24)], ease=True)))
    x = 36
    dip = slide((0, 1, 0), curve(t, [(0, 0), (.6, 0), (1.1, -16), (2, -16), (2.5, 0), (t, 0)], ease=True))
    head = [group([box(x - 6, 54, z - 6, x + 6, 62, z + 6, "lamp_amber"), drum("y", (x, 0, z), 3, (60, 76), "bright", sides=10)], dip),
            group([drum("y", (x, 0, z), 2, (47, 54), "bright", sides=6), box(x - 2.6, 47, z - .6, x + 2.6, 49, z + .6, "graphite")], spin("y", (x, 50, z), .4), dip, when=RUN)]
    return rig((6, 5, 5), group(solids), line, head, lamp(86, 38, 72))


def tyre_mould():
    """A clamshell mould cures one tyre in steam and opens for the next. 4 x 5 x 5."""
    x, t = 32, 8.0
    solids = [box(0, 0, 0, 64, 3, 80, "graphite"), drum("y", (x, 0, 40), 16, (3, 22), "green", sides=22), drum("y", (x, 0, 40), 13, (22, 24), "bright", sides=22), box(x - 7, 3, 64, x + 7, 77, 74, "green_rivet"), box(x - 5, 71, 36, x + 5, 77, 64, "green_rivet"),
              *[drum("y", (a, 0, 64), 1.6, (3, 56), "copper", sides=8) for a in (18, 46)], drum("x", (0, 56, 64), 2, (0, 64), "copper", sides=10), box(4, 3, 70, 60, 30, 78, "gray"), box(8, 12, 69.4, 24, 26, 70.2, "vent")]
    lift = slide((0, 1, 0), curve(t, [(0, 0), (5, 0), (6, 24), (7, 24), (t, 0)], ease=True))
    lid = group([drum("y", (x, 0, 40), 16, (25, 38), "green", "graphite", sides=22), drum("y", (x, 0, 40), 4, (38, 50), "bright", sides=12)], lift)
    glow = group([drum("y", (x, 0, 40), 14.4, (24, 25), "ember", sides=22, glow=True)], shown((x, 24, 40), t, 0, 5), when=RUN)
    fresh = group([drum("y", (x, 0, 40), 9, (24, 28), "graphite", hollow=5, sides=18)], shown((x, 26, 40), t, 5.4, 7), when=RUN)
    return rig((4, 5, 5), group(solids), lid, glow, fresh, puffs((x, 26, 26), 14, 4, 4, 3, "puff", (3, 0)), lamp(x, 77, 50))


def dashboard(x, y, z):
    return [box(x - 5, y, z - 11, x + 3, y + 6, z + 11, "graphite"), box(x - 5.4, y + 2, z - 8, x - 4.8, y + 5, z - 1, "screen", glow=True), drum("x", (0, y + 4, z + 5), 3.6, (x - 8, x - 7), "graphite", hollow=2.6, sides=14),
            box(x - 7.4, y + 3.4, z + 4.4, x - 5, y + 4.6, z + 5.6, "steel"), box(x + 3, y + 1, z - 6, x + 6, y + 5, z + 6, "board")]


def dash_bench():
    """Dashboards and batteries are fitted together on a bench under a light bar. 5 x 4 x 4."""
    z, y, t = 34, 18, 5.0
    solids = [box(0, 0, 0, 80, 3, 64, "graphite"), box(0, 3, z - 13, 80, y - 2, z + 13, "white"), box(0, y - 2, z - 14, 80, y, z + 14, "graphite", up="belt"), *[box(x, 3, 52, x + 3, 60, 55, "gray") for x in (0, 77)],
              box(0, 56, 24, 80, 60, 55, "gray"), box(6, 54, 30, 74, 56, 36, "light", glow=True), box(0, 26, 52, 80, 28, 62, "steel"), box(0, 40, 52, 80, 42, 62, "steel"),
              *[box(6 + 14 * n, 28, 53, 16 + 14 * n, 36, 61, ("lamp_amber", "cyan", "gray")[n % 3]) for n in range(5)], *[box(6 + 14 * n, 42, 53, 16 + 14 * n, 49, 61, ("board", "graphite")[n % 2]) for n in range(5)]]
    line = group([s for x in (14, 40) for s in dashboard(x, y, z)], slide((1, 0, 0), curve(t, [(0, 0), (3.6, 0), (t, 26)], ease=True)))
    hand = group([box(38.6, 34, z - 1.4, 41.4, 54, z + 1.4, "bright"), box(36, 30, z - 4, 44, 34, z + 4, "lamp_amber")], slide((0, 1, 0), curve(t, [(0, 8), (1, 8), (1.5, 0), (2.6, 0), (3.2, 8), (t, 8)], ease=True)))
    return rig((5, 4, 4), group(solids), line, hand, lamp(74, 60, 40))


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


def final_station(parts, size, tall):
    """A hoist lowers one part after another onto the frame until the vehicle is whole, then it sinks away on its lift."""
    w, h, d = (n * 16 for n in size)
    x, z, y, t = w / 2, 58, 12, 12.0
    rail = h - 14
    solids = [box(0, 0, 0, w, 3, d, "gray"), box(0, 3, 26, w, 3.3, 28, "hazard"), box(0, 3, z - 11, w, y - 2, z + 11, "graphite"), box(0, y - 2, z - 20, w, y, z + 20, "graphite", up="belt"), box(0, 3, d - 14, w, 30, d - 2, "gray"),
              *[box(a, 3, s, a + 4, rail, s + 5, "white") for a in (0, w - 4) for s in (20, d - 19)], *[box(a, rail, 20, a + 4, h - 6, d - 12, "white") for a in (0, w - 4)], box(0, h - 6, z - 4, w, h - 1, z + 4, "lamp_amber"),
              *[box(4, rail - 3, s, w - 4, rail - 1, s + 5, "light", glow=True) for s in (32, 84)], *[box(0, rail - 1, s, w, rail + 2, s + 3, "gray") for s in (33, 85)], box(x - .6, h - 6.4, z - 5, x + .6, h - .6, z + 5, "graphite"),
              box(8, 12, d - 14.6, 30, 26, d - 13.9, "screen", glow=True), *[box(36 + 14 * n, 30, d - 13, 47 + 14 * n, 38, d - 4, ("steel", "cast", "graphite", "white")[n % 4]) for n in range(int((w - 40) // 14))]]
    have = parts(x, y, z)
    sink = slide((0, 1, 0), curve(t, [(0, 0), (10.4, 0), (11.8, -62), (t, -62)], ease=True))
    moving = []
    for k, part in enumerate(have):
        at = .4 + 1.5 * k
        drop = slide((0, 1, 0), curve(t, [(0, tall), (at, tall), (at + 1.1, 0), (t, 0)], ease=True))
        moving.append(group(part, shown((x, y + 14, z), t, at, 11.8), drop, sink, when=RUN))
    dips = [(0, 0)] + [p for k in range(len(have)) for p in ((.4 + 1.5 * k, 0), (1.5 + 1.5 * k, -tall * .5), (1.8 + 1.5 * k, 0))] + [(t, 0)]
    moving.append(group([box(x - 9, y + 46, z - 1, x + 9, y + 48, z + 1, "lamp_amber"), box(x - 1, y + 48, z - 1, x + 1, h - 6, z + 1, "graphite")], slide((0, 1, 0), curve(t, dips, ease=True))))
    moving.append(group([s for part in have for s in part], when=["idle", "fault"]))
    return rig(size, group(solids), moving, lamp(w / 2, h - 6, 24))


RIGS = {"car_engine_line": engine_stand, "car_tyre_press": tyre_mould, "car_dash_line": dash_bench, "car_final": lambda: final_station(car_parts, (6, 6, 8), 24),
        "truck_final": lambda: final_station(truck_parts, (8, 7, 8), 26), "digger_final": lambda: final_station(digger_parts, (8, 7, 8), 24)}
BLOCKS = {
    "car_engine_line_t4": "car_engine_line", "car_tyre_press_t4": "car_tyre_press", "car_dash_line_t4": "car_dash_line",
    "car_final_t4": "car_final", "truck_final_t4": "truck_final", "digger_final_t4": "digger_final",
}
CELLS = "shape"
