"""The seaport: a ship-to-shore quay crane whose boom reaches out over the water, and the dock office that runs it.
One block is about a metre. The front (north) faces the land, so a player on the quay looking out to sea
places the crane with its boom reaching away over the water; its legs straddle the truck lanes."""
import json

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, spin
from pack_rigs_chip import RUN

STILL = ["idle", "fault"]
TONE, TRIM = "lamp_amber", "white"


def about(r):
    """The same rig turned half round, so what was drawn to the north faces south."""
    r = json.loads(json.dumps(r))  # groups share their motions, so take separate copies first
    w, _, d = (16 * n for n in r["size"])
    for g in r["groups"]:
        for s in g["solids"]:
            if "box" in s:
                x0, y0, z0, x1, y1, z1 = s["box"]
                s["box"] = [w - x1, y0, d - z1, w - x0, y1, d - z0]
            else:
                a, e = s["drum"], s["drum"]["span"]
                x, y, z = a["at"]
                a["at"] = [w - x, y, d - z]
                if a["axis"] != "y":
                    far = w if a["axis"] == "x" else d
                    a["span"] = [far - e[1], far - e[0]]
        for op in g.get("ops", []):
            for o in op.values():
                if "dir" in o:
                    o["dir"] = [-o["dir"][0], o["dir"][1], -o["dir"][2]]
                if "pivot" in o:
                    o["pivot"] = [w - o["pivot"][0], o["pivot"][1], d - o["pivot"][2]]
    return r


def cargo(x, y, z, tex, long=96, wide=40, tall=40):
    """A shipping box with its long side across the quay (east-west), ribbed doors and corner posts."""
    x0, x1, z0, z1 = x - long / 2, x + long / 2, z - wide / 2, z + wide / 2
    out = [box(x0, y, z0, x1, y + tall, z1, tex)]
    out += [box(a, y, b, a + 3, y + tall, b + 3, "graphite") for a in (x0 - .4, x1 - 2.6) for b in (z0 - .4, z1 - 2.6)]
    out += [box(a, y + 3, z0 - .8, a + 3, y + tall - 3, z0, tex) for a in range(int(x0) + 8, int(x1) - 6, 9)]
    out += [box(a, y + 3, z1, a + 3, y + tall - 3, z1 + .8, tex) for a in range(int(x0) + 8, int(x1) - 6, 9)]
    return out


def quay_crane():
    """Lifts one box at a time off the ship, runs it back along the boom and sets it down between its legs. 12 x 26 x 32."""
    w, h, d = 192, 416, 512
    t, mid, rail = 16.0, w / 2, 300
    near, far = 200, 456
    solids = []
    for x in (8, w - 24):
        for z in (near, far):
            solids += [box(x, 14, z, x + 16, rail, z + 16, TONE), box(x - 4, 6, z - 22, x + 20, 16, z + 38, "graphite")]
            solids += [drum("x", (0, 6, z + a), 6, (x + 2, x + 14), "steel", sides=14) for a in (-14, 4, 26)]
        solids += [box(x + 2, 96, near + 16, x + 14, 110, far, TONE), box(x + 1, rail - 22, near - 4, x + 15, rail, far + 20, TONE)]
        # Braces between the legs, stepped like a stair of girders.
        solids += [box(x + 5, 110 + 21 * n, near + 16 + 30 * n, x + 11, 134 + 21 * n, near + 50 + 30 * n, TRIM) for n in range(8)]
    solids += [box(0, 0, z - 6, w, 3, z + 22, "gray") for z in (near, far)]
    solids += [box(0, 3, z + 5, w, 6, z + 11, "bright") for z in (near, far)]
    solids += [box(8, y, z + 2, w - 8, y + 14, z + 14, TONE) for z in (near, far) for y in (112, rail - 20)]
    # Twin boom girders run the whole depth, tied across at both ends.
    boom = [box(x, rail, 0, x + 14, rail + 20, d, TONE) for x in (52, w - 66)]
    boom += [box(x + 5, rail - 3, 4, x + 9, rail, d - 4, "bright") for x in (52, w - 66)]
    boom += [box(52, rail + 2, z, w - 52, rail + 18, z + 8, TONE) for z in (0, d - 8)]
    boom += [box(x, rail + 32, 0, x + 1.5, rail + 33.5, d, TRIM) for x in (50, w - 51)]
    boom += [box(x, rail + 20, z, x + 1.5, rail + 33, z + 1.5, TRIM) for x in (50, w - 51) for z in range(4, d, 36)]
    # The mast and the stays that hold the boom.
    mast = [box(x, rail + 20, near, x + 12, h - 6, near + 14, TONE) for x in (54, w - 66)] + [box(50, h - 16, near - 2, w - 50, h, near + 16, TONE)]
    for x in (58, w - 62):
        for a, b, n in ((near, 24, 11), (near + 14, d - 40, 11)):
            for i in range(n):
                z0, z1 = a + (b - a) * i / n, a + (b - a) * (i + 1) / n
                y = h - 12 - (h - rail - 34) * (i + 1) / n
                solids.append(box(x, y, min(z0, z1), x + 4, y + (h - rail - 34) / n + 4, max(z0, z1), TRIM))
    house = [box(58, rail + 20, far - 60, w - 58, rail + 70, far + 40, TRIM), box(57, rail + 34, far - 48, 58, rail + 58, far + 26, "vent_white"), box(70, rail + 70, far - 40, w - 70, rail + 78, far + 20, "gray")]
    lanes = [box(x, 0, near + 40, x + 3, 1, far - 20, "hazard") for x in (40, mid - 1, w - 43)]
    lanes += cargo(mid, 1, near + 86, "cyan") + cargo(mid, 41, near + 86, "red") + cargo(mid, 1, near + 206, "green")
    # The trolley's trip: down over the ship, up, back over the quay, down, up, out again.
    run = slide((0, 0, 1), curve(t, [(0, 0), (3.5, 0), (8, 290), (12, 290), (t, 0)], ease=True))
    drop = slide((0, 1, 0), curve(t, [(0, 0), (1.6, -150), (3.5, 0), (8, 0), (9.8, -205), (12, 0), (t, 0)], ease=True))
    z = 50
    cab = [box(48, rail + 20, z - 24, w - 48, rail + 28, z + 24, "graphite"), box(mid - 18, rail + 28, z - 16, mid + 18, rail + 42, z + 16, TRIM), box(w - 66, rail - 36, z - 14, w - 42, rail - 8, z + 14, TRIM), box(w - 65, rail - 32, z - 14.6, w - 43, rail - 14, z - 14, "screen", glow=True)]
    spread = [box(mid - 48, rail - 60, z - 5, mid + 48, rail - 54, z + 5, TONE), *[box(a, rail - 62, z - 20, a + 6, rail - 55, z + 20, TONE) for a in (mid - 48, mid + 42)], box(mid - 14, rail - 54, z - 9, mid + 14, rail - 46, z + 9, "graphite")]
    load = cargo(mid, rail - 102, z, "copper")
    # Ropes are drawn as short lengths that follow the spreader, so they never poke through the boom.
    ropes = [group([box(a, rail - 46 + 26 * n, z + b, a + 1.2, rail - 20 + 26 * n, z + b + 1.2, "graphite") for a in (mid - 12, mid + 11) for b in (-7, 6)], slide((0, 1, 0), curve(t, [(s, min(0, v + 22 * n) if n else v) for s, v in ((0, 0), (1.6, -150), (3.5, 0), (8, 0), (9.8, -205), (12, 0), (t, 0))], ease=True)), run, when=RUN) for n in range(8)]
    moving = [group(cab, run, when=RUN), group(spread, drop, run, when=RUN), group(load, shown((mid, rail - 80, z), t, 1.7, 9.7), drop, run, when=RUN), *ropes]
    rest = group(cab + spread, slide((0, 0, 1), curve(1, [(0, 150), (1, 150)])), when=STILL)
    return about(rig((12, 26, 32), group(solids + boom + mast + house + lanes), moving, rest, lamp(mid, h, near + 7), lamp(mid, rail + 20, 6)))


def cargo_ship():
    """The freighter: bow to the east, waterline 48 units (3 m) above the keel. 64 x 22 x 14; it carries no boxes itself."""
    w, d, mid = 1024, 224, 112
    keel, deck = 0, 112
    out = []
    # Hull in slices: full amidships, drawn in toward bow and stern, red below the waterline.
    ends = [(0, 24, 78), (24, 60, 94), (60, 800, 108), (800, 860, 98), (860, 910, 82), (910, 955, 60), (955, 990, 36), (990, 1016, 16)]
    for x0, x1, half in ends:
        rise = 0 if x0 >= 60 else 18
        out += [box(x0, keel + rise, mid - half * .82, x1, 20 + rise / 2, mid + half * .82, "red"), box(x0, 18, mid - half * .94, x1, 52, mid + half * .94, "red"),
                box(x0, 52, mid - half, x1, 58, mid + half, "white"), box(x0, 58, mid - half, x1, deck, mid + half, "cyan")]
        top = deck + (26 if x0 >= 860 else 0)
        if top > deck:
            out.append(box(x0, deck, mid - half - 1, x1, top, mid + half + 1, "cyan"))
        out += [box(x0, top, mid + f * half - (2 if f > 0 else 0), x1, top + 14, mid + f * half + (2 if f < 0 else 0), "white") for f in (-1, 1)]
    out += [box(1000, 40, mid - 10, 1024, 60, mid + 10, "red"), drum("x", (0, 46, mid), 12, (1008, 1022), "red", sides=14)]
    # Hatch covers and cell guides under the boxes.
    out += [box(230 + 101 * n, deck, mid - 84, 326 + 101 * n, deck + 8, mid + 84, "graphite") for n in range(6)]
    out += [box(226 + 101 * n, deck, mid + f * 86 - 2, 230 + 101 * n, deck + 40, mid + f * 86 + 2, "lamp_amber") for n in range(7) for f in (-1, 1)]
    # Accommodation block, bridge wings, funnel and masts aft.
    out += [box(96, deck, mid - 86, 200, deck + 40, mid + 86, "white"), box(104, deck + 40, mid - 72, 196, deck + 150, mid + 72, "white"), box(112, deck + 150, mid - 108, 192, deck + 182, mid + 108, "white"), box(108, deck + 182, mid - 90, 196, deck + 188, mid + 90, "gray")]
    out += [box(192, deck + 158, mid - 104, 193, deck + 176, mid + 104, "screen", glow=True)]
    out += [box(196, deck + 50 + 24 * n, mid - 62 + 26 * k, 197, deck + 62 + 24 * n, mid - 48 + 26 * k, "screen") for n in range(4) for k in range(5)]
    out += [box(40, deck, mid - 34, 92, deck + 130, mid + 34, "cyan"), box(38, deck + 96, mid - 36, 94, deck + 112, mid + 36, "white"), drum("y", (66, 0, mid), 14, (deck + 130, deck + 146), "graphite", "soot", sides=16)]
    out += [box(148, deck + 188, mid - 3, 154, deck + 236, mid + 3, "white"), box(150, deck + 214, mid - 34, 152, deck + 217, mid + 34, "white"), box(940, deck + 40, mid - 3, 946, deck + 110, mid + 3, "white"), box(938, deck + 104, mid - 5, 948, deck + 112, mid + 5, "light", glow=True)]
    out += [drum("z", (900, deck + 34, 0), 9, (mid + f * 24 - 8, mid + f * 24 + 8), "graphite", sides=14) for f in (-1, 1)]
    # Orange lifeboats on the quarters.
    out += [box(112, deck + 62, mid + f * 88 - 12, 176, deck + 84, mid + f * 88 + 12, "lamp_amber") for f in (-1, 1)]
    sweep = group([box(134, deck + 236, mid - 1.5, 168, deck + 240, mid + 1.5, "graphite")], spin("y", (151, deck + 238, mid), 3), always=True)
    smoke = [dict(g, always=True) for g in puffs((66, deck + 146, mid), 6, 5, 5, 4, "puff", (-14, 0))]
    return rig((64, 23, 14), group(out), sweep, smoke)


def freight_box(tex):
    """One box as it stands on deck, long side along the ship. 6 x 2.5 x 2.5 m, in a cell of 6 x 3 x 3."""
    return lambda: rig((6, 3, 3), group(cargo(48, 0, 24, tex)))


def dock_office():
    """The control desk of a berth: a plotting table with the sea lane on it, under a mast with a radar bar. 1 x 2 x 1 block."""
    t = 4.0
    solids = [box(0, 0, 0, 16, 2, 16, "graphite"), box(1, 2, 2, 15, 11, 15, "white"), box(1, 11, 1, 15, 12.5, 15, "gray"), box(2, 12.5, 2, 14, 12.8, 9, "screen", glow=True), box(3, 4, 1.4, 13, 9, 2, "vent_white"),
              box(2, 12.5, 10, 14, 28, 15, "white"), box(3, 15, 9.6, 13, 26, 10, "screen", glow=True), box(7, 28, 11.6, 9, 29, 13.4, "steel"), box(0, 2, 0, 16, 2.6, 1, "hazard")]
    bar = [box(2, 29, 11.5, 14, 31, 13.5, TONE)]
    return rig((1, 2, 1), group(solids), group(bar, spin("y", (8, 30, 12.5), t)))


MACHINES = {"quay_crane": quay_crane, "dock_office": dock_office}
# The ship and its boxes are not blocks: the client stands them on the water by name.
BOXES = ["red", "green", "cyan", "copper", "white", "violet"]
RIGS = {**MACHINES, "cargo_ship": cargo_ship, **{f"freight_box_{n}": freight_box(tex) for n, tex in enumerate(BOXES)}}
LOOSE = tuple(name for name in RIGS if name not in MACHINES)
BLOCKS = {f"{k}_t4": k for k in MACHINES}
CELLS = "shape"
