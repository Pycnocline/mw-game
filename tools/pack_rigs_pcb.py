"""Stations of the circuit board plant: foil mill, laminating press, drill, etcher, screen printer,
placers, reflow oven and testers. One block to the metre; boards travel from west to east.
Control cabinets and loading tables are separate shared parts, so no station carries its own."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, sparks, spin, swell
from pack_rigs_chip import RUN, cabinet


def bed(w, depth=48, top=14, z=0):
    """The waist-high frame a station stands on, with a belt running along it at `top`."""
    mid = z + depth / 2
    return [*cabinet(0, 0, z, w, top - 2, z + depth), box(0, top - 2, mid - 9, w, top, mid + 9, "graphite", up="belt"),
            box(0, top - 2, mid - 10.5, w, top + 1.5, mid - 9, "bright"), box(0, top - 2, mid + 9, w, top + 1.5, mid + 10.5, "bright")]


def boards(w, y, z, pitch, period, tex, parts=None):
    """Boards on the belt that step one pitch to the east each period."""
    out = []
    for k in range(int(w // pitch) - 1):
        x = 3 + pitch * k
        out.append(box(x, y, z - 7, x + pitch - 6, y + .8, z + 7, tex))
        if parts:
            out += [box(x + 2 + 4 * i, y + .8, z - 4 + 5 * (i % 2), x + 4.4 + 4 * i, y + 1.8, z - 2 + 5 * (i % 2), parts) for i in range(int((pitch - 9) // 4))]
    return group(out, slide((1, 0, 0), curve(period, [(0, 0), (period * .7, 0), (period, pitch)], ease=True)))


def canopy(w, y0, y1, z0, z1, tex="white", window="screen"):
    """A closed hood over the belt: end posts, a windowed front and a lid."""
    return [*[box(x, y0, z, x + 3, y1, z + 3, tex) for x in (0, w - 3) for z in (z0, z1 - 3)], box(0, y1, z0, w, y1 + 8, z1, tex),
            box(3, y1 - 3, z1 - 3, w - 3, y1, z1, tex), box(3, y0, z1 - 1.5, w - 3, y1 - 3, z1 - .8, "graphite"), box(8, y1 + 2, z0 - .4, w - 8, y1 + 5, z0, window, glow=True)]


def foil_mill():
    """Copper plate squeezed between roll stacks into a thin bright coil. 5 x 4 x 3."""
    solids = [box(0, 0, 0, 80, 4, 48, "graphite"), *[box(x, 4, z, x + 6, 54, z + 8, "green_rivet") for x in (26, 46) for z in (6, 34)], box(24, 54, 6, 54, 62, 42, "green_rivet"),
              box(2, 4, 14, 14, 24, 34, "gray"), box(64, 4, 16, 70, 24, 20, "steel"), box(64, 4, 28, 70, 24, 32, "steel"), box(14, 23, 17, 39, 24.6, 31, "copper")]
    rolls = [group([drum("z", (39, y, 0), r, (12, 36), "bright", "steel", sides=16), box(38, y - r + 1, 11.6, 40, y + r - 1, 12, "graphite")],
                   spin("z", (39, y, 24), turn), when=RUN) for y, r, turn in ((18, 5.5, 1), (30, 5.5, -1), (43, 7, 1.4))]
    still = [group([drum("z", (39, y, 0), r, (12, 36), "bright", "steel", sides=16)], when=["idle", "fault"]) for y, r in ((18, 5.5), (30, 5.5), (43, 7))]
    foil = group([box(39, 23.6, 17, 68, 24.2, 31, "copper")])
    coil = group([drum("z", (68, 34, 0), 11, (16, 32), "copper", "coil", sides=20), box(67, 24, 15.4, 69, 44, 16, "graphite")], spin("z", (68, 34, 24), 4), when=RUN)
    idle = group([drum("z", (68, 34, 0), 11, (16, 32), "copper", "coil", sides=20)], when=["idle", "fault"])
    return rig((5, 4, 3), group(solids), rolls, still, foil, coil, idle, lamp(52, 62, 38))


def press():
    """Heated platens stack foil and resin sheets into boards. 4 x 5 x 3."""
    solids = [box(0, 0, 0, 64, 14, 48, "green_rivet"), *[drum("y", (x, 0, z), 3, (14, 66), "bright", sides=12) for x in (8, 56) for z in (8, 40)],
              box(2, 66, 2, 62, 76, 46, "green_rivet"), drum("y", (32, 0, 24), 10, (56, 66), "steel", sides=16), box(6, 14, 6, 58, 20, 42, "steel_rivet"),
              box(12, 68, 1.6, 52, 72, 2, "lamp_amber", glow=True)]
    close = slide((0, 1, 0), curve(4, [(0, 0), (.9, -11), (2.8, -11), (3.6, 0), (4, 0)], ease=True))
    platens = group([box(6, 40 + 6 * k, 6, 58, 43 + 6 * k, 42, "steel_rivet") for k in range(2)] + [drum("y", (32, 0, 24), 4, (49, 64), "bright", sides=12)], close)
    stack = group([box(10, 20 + 2.4 * k, 10, 54, 21.2 + 2.4 * k, 38, "copper" if k % 2 else "timber") for k in range(5)])
    hot = group([box(5.6, 39, 5.6, 58.4, 40.4, 42.4, "hot", glow=True)], close, when=RUN)
    return rig((4, 5, 3), group(solids), platens, stack, hot, puffs((32, 34, 6), 8, 2, 4, 2, "puff", (0, -3)), lamp(56, 76, 24))


def drill():
    """A gantry of spindles pecks rows of holes into the boards. 4 x 3 x 3."""
    solids = [*bed(64), *[box(x, 14, z, x + 5, 36, z + 6, "white") for x in (6, 53) for z in (4, 38)], box(6, 36, 18, 58, 46, 30, "white"), box(12, 40, 17.6, 52, 43, 18, "cyan", glow=True)]
    peck = slide((0, 1, 0), curve(1, [(0, 0), (.3, -7), (.45, -7), (.7, 0), (1, 0)]))
    cross = slide((1, 0, 0), curve(6, [(0, -6), (3, 6), (6, -6)], ease=True))
    heads = [group([box(x - 3, 28, 21, x + 3, 36, 27, "gray"), drum("y", (x, 0, 24), 1, (23, 28), "bright", sides=8)], peck, cross) for x in (20, 32, 44)]
    return rig((4, 3, 3), group(solids), boards(64, 14, 24, 28, 6, "copper"), heads, sparks((32, 16, 24), 1, .3, 6), lamp(60, 46, 24))


def etcher():
    """One section of the etching bath, open at both ends so sections join into a line. 4 x 3 x 3."""
    solids = [*bed(64), *canopy(64, 14, 36, 2, 46), *[box(x, 33, 6, x + 4, 36, 42, "steel") for x in (20, 40)], drum("y", (32, 0, 8), 4, (44, 48), "steel", sides=12)]
    glass = group([box(4, 14, 4, 60, 16, 6, "violet")])
    spray = [group([box(x + 1, 18, z, x + 3, 32, z + 1, "cyan", glow=True)], swell((x + 2, 32, z), curve(.6, [(0, .4), (.3, 1), (.6, .4)], phase=x / 90)), when=RUN) for x in (20, 40) for z in (16, 30)]
    return rig((4, 3, 3), group(solids), glass, boards(64, 14, 24, 28, 4, "copper"), spray, puffs((32, 46, 8), 2, 2, 3, 2.4, "puff", (2, 0)), lamp(4, 44, 6))


def printer():
    """A squeegee sweeps green resist across a screen over each board. 4 x 3 x 3."""
    solids = [*bed(64), *[box(x, 14, z, x + 4, 30, z + 4, "gray") for x in (10, 50) for z in (6, 38)], box(10, 30, 6, 54, 32, 10, "steel"), box(10, 30, 38, 54, 32, 42, "steel"),
              box(12, 25, 13, 52, 25.6, 35, "green_rivet"), box(10, 32, 40, 54, 44, 44, "white"), box(16, 35, 39.6, 48, 41, 40, "screen", glow=True)]
    sweep = slide((1, 0, 0), curve(2, [(0, -14), (1, 14), (2, -14)], ease=True))
    blade = group([box(30, 26, 12, 34, 32, 36, "graphite"), box(31, 32, 20, 33, 38, 28, "bright")], sweep)
    return rig((4, 3, 3), group(solids), boards(64, 14, 24, 28, 2, "timber"), blade, lamp(58, 32, 8))


def placer(head, size_x, period, reels):
    """A hood over the belt with feeder reels in front and heads darting over the board."""
    w = 16 * size_x
    solids = [*bed(w, 48, 14), *canopy(w, 14, 38, 2, 46), box(8, 34, 22, w - 8, 37, 26, "bright")]
    feeders = [group([drum("z", (x, 20, 0), 6, (z, z + 3), reels, "gray", sides=14), box(x - .6, 15, z - .3, x + .6, 25, z, "graphite")], spin("z", (x, 20, z + 1.5), 5), when=RUN)
               for x in range(12, w - 8, 16) for z in (-.01,)]
    heads = []
    for k in range(3):
        x = 18 + k * (w - 36) / 2
        hop = slide((0, 1, 0), curve(period, [(0, 0), (.25 * period, -11), (.4 * period, 0), (.65 * period, 0), (.85 * period, -11), (period, 0)], phase=k * period / 3))
        cross = slide((1, 0, 0), curve(period * 2, [(0, -6), (period, 6), (period * 2, -6)], ease=True, phase=k * .3))
        heads.append(group([box(x - 4, 30, 20, x + 4, 36, 28, head), drum("y", (x, 0, 24), .9, (26, 30), "bright", sides=8)], hop, cross))
    return rig((size_x, 3, 3), group(solids), feeders, boards(w, 14, 24, 25, period * 2, "green_rivet", "graphite"), heads, lamp(w - 4, 46, 6))


def mounter():
    return placer("white", 5, 1, "copper")


def chip_mounter():
    return placer("violet", 5, 1.4, "brass")


def reflow():
    """One heated zone of the reflow tunnel, open at both ends so zones join up. 4 x 3 x 3."""
    solids = [*bed(64), *canopy(64, 14, 34, 2, 46, "steel_rivet", "lamp_amber"), box(26, 42, 14, 38, 46, 34, "gray"), drum("y", (32, 0, 24), 4, (46, 48), "graphite", sides=12)]
    heat = group([box(x, 30, 8, x + 20, 32, 40, "hot", glow=True) for x in (8, 36)], when=RUN)
    fan = group([box(27, 46.1, 23, 37, 46.6, 25, "bright")], spin("y", (32, 46, 24), .8), when=RUN)
    return rig((4, 3, 3), group(solids), boards(64, 14, 24, 28, 4, "green_rivet", "bright"), heat, fan, lamp(4, 42, 6))


def tester():
    """A camera bridge scans each board with a line of light. 3 x 3 x 3."""
    solids = [*bed(48), *canopy(48, 14, 36, 2, 46), drum("y", (24, 0, 24), 5, (30, 36), "graphite", sides=14), drum("y", (24, 0, 24), 2.4, (27, 30), "cyan", sides=10, glow=True)]
    scan = group([box(23.5, 15.4, 15, 24.5, 16, 33, "cyan", glow=True)], slide((1, 0, 0), curve(2, [(0, -9), (1, 9), (2, -9)])), when=RUN)
    return rig((3, 3, 3), group(solids), boards(48, 14, 24, 21, 2, "green_rivet", "bright"), scan, lamp(44, 44, 6))


def flying_probe():
    """Two needles hop from pad to pad over the finished main board. 4 x 3 x 3."""
    solids = [*bed(64), *[box(x, 14, z, x + 4, 40, z + 4, "white") for x in (4, 56) for z in (4, 40)], box(4, 38, 4, 60, 44, 8, "white"), box(4, 38, 40, 60, 44, 44, "white"),
              box(16, 39, 3.6, 48, 43, 4, "screen", glow=True),
              box(4, 14, 36, 60, 44, 46, "white"), box(8, 22, 35.4, 56, 36, 36, "screen", glow=True)]
    probes = []
    for k, x in enumerate((24, 40)):
        jump = slide((0, 1, 0), curve(.8, [(0, 0), (.3, -8), (.45, -8), (.8, 0)], phase=.4 * k))
        roam = slide((0, 0, 1), curve(3, [(0, -5), (1.5, 5), (3, -5)], phase=1.5 * k))
        probes.append(group([box(x - 2, 30, 22, x + 2, 34, 26, "gray"), drum("y", (x, 0, 24), .6, (24, 30), "bright", sides=6), box(x - .8, 34, 6, x + .8, 38, 42, "steel")], jump, roam))
    return rig((4, 3, 3), group(solids), boards(64, 14, 24, 28, 3, "green_rivet", "graphite"), probes, lamp(58, 44, 42))


RIGS = {"pcb_foil_mill": foil_mill, "pcb_press": press, "pcb_drill": drill, "pcb_etcher": etcher, "pcb_printer": printer,
        "pcb_mounter": mounter, "pcb_reflow": reflow, "pcb_tester": tester, "pcb_chip_mounter": chip_mounter, "pcb_flying_probe": flying_probe}
BLOCKS = {"pcb_foil_mill_t4": "pcb_foil_mill", "pcb_press_t4": "pcb_press", "pcb_drill_t4": "pcb_drill", "pcb_etcher_t4": "pcb_etcher",
          "pcb_printer_t4": "pcb_printer", "pcb_mounter_t4": "pcb_mounter", "pcb_reflow_t4": "pcb_reflow", "pcb_tester_t4": "pcb_tester",
          "pcb_mounter_t5": "pcb_chip_mounter", "pcb_tester_t5": "pcb_flying_probe"}
CELLS = "shape"
