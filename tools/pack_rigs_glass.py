"""Full-size machines of the glass plant, one block to the metre: soda kiln, pot kiln, batch tower, melter
section, float bath, annealing lehr, cutting bridge, tempering furnace and polisher. The long ones are sections:
glass enters each at the west end and leaves at the east, at the same height, so they butt up into one line."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, swell
from pack_rigs_chip import RUN, cabinet, console

BED = 24  # height of the glass everywhere on the line
IDLE = ["idle", "fault"]


def base(w, d):
    return [box(0, 0, 0, w * 16, 4, d * 16, "graphite"), box(2, 4, 2, w * 16 - 2, 4.6, d * 16 - 2, "gray")]


def rollers(x0, x1, z0, z1, pitch=14, period=1.6):
    """Driven rollers across the bed, turning while the line runs."""
    out, rest = [], []
    for x in range(int(x0) + 4, int(x1) - 3, pitch):
        make = lambda x=x: [drum("z", (x, BED - 4, 0), 3, (z0, z1), "steel", "graphite", sides=10),
                            box(x - .6, BED - 7.2, z0 - .4, x + .6, BED - .8, z0 + .2, "graphite")]
        out.append(group(make(), spin("z", (x, BED - 4, z0), period), when=RUN))
        rest += make()
    out.append(group(rest, when=IDLE))
    frame = [box(x0, 4.6, z, x1, BED - 4, z + 2, "gray") for z in (z0 - 2, z1)]
    return out, frame


def marks(x0, x1, z0, z1, pitch, tex, period, y=BED, glow=False):
    """Thin bars riding the glass to the east, so the ribbon reads as moving."""
    bars = [box(x, y, z0, x + 1.2, y + .5, z1, tex, glow=glow) for x in range(int(x0), int(x1 - pitch), pitch)]
    return group(bars, slide((1, 0, 0), curve(period, [(0, 0), (period, pitch)])), when=RUN)


def soda_kiln():
    """A short rotary kiln on two rollers, fired from the west, with a bagging hopper. 8 x 5 x 4."""
    axis = (0, 34, 32)
    solids = [*base(8, 4), *[box(x, 4.6, 14, x + 8, 20, 50, "gray") for x in (34, 82)],
              *cabinet(2, 4.6, 14, 20, 52, 50, "gray"), box(20, 28, 26, 26, 40, 38, "graphite"),
              *cabinet(108, 4.6, 6, 126, 34, 30), *console(111, 22, 6),
              drum("y", (112, 0, 46), 12, (30, 68), "bright", sides=16), drum("y", (112, 0, 46), 6, (18, 30), "steel", sides=12),
              box(108, 4.6, 42, 116, 18, 50, "gray"), drum("y", (12, 0, 40), 5, (52, 80), "gray", "graphite", sides=10),
              box(2, 4, 62, 126, 8, 64, "lamp_amber")]
    shell = [drum("x", axis, 14, (26, 104), "steel_rivet", "graphite", sides=16),
             *[drum("x", axis, 16, (x, x + 4), "graphite", hollow=13, sides=16) for x in (34, 62, 90)],
             box(56, 47, 30, 62, 50, 34, "copper")]
    fire = group([box(21, 30, 25.4, 25, 38, 26.4, "hot", glow=True)], when=RUN)
    return rig((8, 5, 4), group(solids), group(shell, spin("x", (26, 34, 32), 6), when=RUN), group(shell, when=IDLE), fire,
               puffs((12, 74, 40), 6, 3, 4, 5, "puff", (8, 0)), lamp(118, 34, 12))


def pot_kiln():
    """A brick pot kiln with a working mouth and a tall flue. 5 x 6 x 5."""
    c = (36, 0, 46)
    solids = [*base(5, 5), drum("y", c, 30, (4.6, 46), "brick", sides=20), drum("y", c, 31.6, (20, 23), "steel_rivet", hollow=28, sides=20),
              drum("y", c, 24, (46, 56), "brick", sides=18), drum("y", c, 14, (56, 63), "brick", sides=14),
              box(24, 18, 12, 48, 38, 20, "graphite"), box(22, 14, 6, 50, 18, 18, "cast"),
              drum("y", (68, 0, 66), 7, (4.6, 96), "brick", "graphite", sides=12), box(52, 40, 54, 68, 48, 66, "brick"),
              box(62, 4.6, 8, 78, 16, 28, "cast"), box(64, 16, 10, 76, 20, 26, "ceramic"), *console(64, 40, 8), box(68, 4.6, 7, 71, 36, 9, "gray")]
    mouth = group([box(28, 21, 11.2, 44, 34, 12.4, "hot", glow=True)], when=RUN)
    cold = group([box(28, 21, 11.2, 44, 34, 12.4, "dull")], when=IDLE)
    return rig((5, 6, 5), group(solids), mouth, cold, puffs((68, 96, 66), 1, 3, 4, 6, "puff", (6, 2)), lamp(6, 46, 74))


def batcher():
    """Three silos over a weigh belt that carries the mix out to the east. 5 x 11 x 5."""
    solids = [*base(5, 5)]
    for x, z, t in ((18, 56, "bright"), (44, 56, "white"), (62, 28, "steel")):
        solids += [drum("y", (x, 0, z), 14 if x < 60 else 12, (70, 160), t, "graphite", sides=18),
                   drum("y", (x, 0, z), 7, (52, 70), "steel", sides=12), drum("y", (x, 0, z), 3, (34, 52), "steel", sides=8),
                   *[box(x + a - 1.4, 4.6, z + b - 1.4, x + a + 1.4, 74, z + b + 1.4, "gray") for a in (-11, 11) for b in (-11, 11)]]
    solids += [box(2, 160, 40, 78, 163, 72, "gray"), box(2, 172, 40, 78, 176, 42, "lamp_amber"),
               *[box(x, 163, 40, x + 1.4, 172, 41.4, "gray") for x in range(2, 78, 15)],
               box(6, 24, 46, 78, 28, 66, "graphite", up="belt"), box(30, 24, 18, 72, 28, 38, "graphite", up="belt"),
               box(62, 24, 38, 72, 28, 46, "graphite"), box(72, BED, 40, 80, 34, 56, "cast"),
               *cabinet(4, 4.6, 6, 26, 40, 24), *console(9, 26, 6)]
    loads = group([box(x, 28, 52, x + 6, 31, 60, "ceramic") for x in (8, 26, 44)], slide((1, 0, 0), curve(1.8, [(0, 0), (1.8, 18)])), when=RUN)
    drive = group([drum("z", (8, 26, 0), 4, (44, 68), "green_rivet", "steel", sides=12), box(7, 22, 43.4, 9, 30, 44.2, "steel")], spin("z", (8, 26, 44), 1.4), when=RUN)
    return rig((5, 11, 5), group(solids), loads, drive, lamp(76, 176, 40))


def melter():
    """A section of the melting tank: brick walls, burner ports down both sides and its own stack. 8 x 10 x 6."""
    solids = [*base(8, 6), box(0, 4.6, 14, 128, 40, 82, "brick"), box(0, 40, 18, 128, 54, 78, "brick"), box(0, 54, 26, 128, 60, 70, "brick"),
              *[box(x, 4.6, z, x + 3, 62, z + 3, "steel") for x in range(2, 128, 30) for z in (11, 82)],
              *[box(0, y, z, 128, y + 2.4, z + 2, "steel_rivet") for y in (24, 58) for z in (12, 82)],
              # regenerator ducts and the stack
              box(20, 44, 82, 34, 60, 96, "brick"), box(94, 44, 82, 108, 60, 96, "brick"),
              drum("y", (104, 0, 86), 9, (4.6, 160), "brick", "graphite", sides=14),
              *[drum("y", (104, 0, 86), 10.4, (y, y + 3), "steel_rivet", hollow=8, sides=14) for y in (70, 112, 152)],
              drum("x", (0, 68, 48), 4, (0, 128), "copper", sides=10), box(62, 60, 46, 66, 68, 50, "copper"),
              *cabinet(52, 4.6, 4, 76, 34, 16), *console(58, 22, 4)]
    fire, dark = [], []
    for x in (10, 36, 80, 106):
        solids.append(box(x, 24, 11.6, x + 14, 38, 14, "graphite"))
        fire.append(box(x + 2, 26, 11, x + 12, 36, 12, "hot", glow=True))
        dark.append(box(x + 2, 26, 11, x + 12, 36, 12, "dull"))
    return rig((8, 10, 6), group(solids), group(fire, when=RUN), group(dark, when=IDLE),
               puffs((104, 160, 86), 0.1, 3, 4, 7, "puff", (10, 0)), lamp(70, 34, 6))


def float_bath():
    """A section of the float bath: a low sealed trough with windows onto the glowing ribbon. 12 x 3 x 6."""
    solids = [*base(12, 6), box(0, 4.6, 12, 192, 18, 84, "cast"), box(0, 18, 16, 192, BED - 1, 80, "bright"),
              *[box(0, 18, z, 192, 34, z + 4, "cast_rivet") for z in (12, 80)],
              *[box(x, 34, 12, x + 6, 46, 84, "white") for x in range(0, 192, 46)], box(186, 34, 12, 192, 46, 84, "white"),
              *[box(0, 44, z, 192, 48, z + 6, "white") for z in (26, 64)],
              *[drum("y", (x, 0, 90), 3, (4.6, 40), "copper", sides=8) for x in (24, 72, 120, 168)],
              box(20, 40, 82, 172, 43, 92, "copper"), *[box(x, 4.6, 0, x + 10, 30, 8, "gray") for x in (30, 150)],
              *console(92, 22, 5), box(96, 4.6, 4, 99, 20, 6, "gray"), box(0, 4.6, 94, 192, 6, 96, "lamp_amber")]
    ribbon = group([box(0, BED - 1, 30, 192, BED, 66, "hot", glow=True)], when=RUN)
    cold = group([box(0, BED - 1, 30, 192, BED, 66, "screen")], when=IDLE)
    return rig((12, 3, 6), group(solids), ribbon, cold, marks(2, 190, 30, 66, 24, "fire", 2.4, glow=True), lamp(100, 30, 6))


def lehr():
    """A section of the annealing tunnel: insulated hoods over rollers, cooling fans on top. 12 x 4 x 6."""
    spinning, frame = rollers(0, 192, 26, 70)
    solids = [*base(12, 6), *frame, box(0, BED - 1, 30, 192, BED, 66, "cyan")]
    for x in (6, 70, 134):
        solids += [box(x, 34, 14, x + 52, 52, 82, "white"), box(x - .4, 49, 13.6, x + 52.4, 52.4, 82.4, "graphite"),
                   *[box(x + a, 4.6, z, x + a + 3, 34, z + 3, "gray") for a in (0, 49) for z in (14, 79)],
                   box(x + 16, 40, 13.2, x + 36, 46, 14, "screen", glow=True), drum("y", (x + 26, 0, 48), 11, (52, 56), "graphite", hollow=8, sides=14)]
    solids += [drum("x", (0, 58, 88), 4, (6, 186), "steel", sides=10), *[box(x, 4.6, 86, x + 3, 58, 90, "steel") for x in (8, 96, 182)],
               *cabinet(96, 4.6, 0, 122, 30, 8), box(0, 4.6, 94, 192, 6, 96, "lamp_amber"), box(0, 60, 86, 8, 64, 90, "steel")]
    fans = [group([box(x + 17, 56, 47, x + 35, 57, 49, "bright"), box(x + 25, 56, 39, x + 27, 57, 57, "bright")], spin("y", (x + 26, 56, 48), 1.1), when=RUN)
            for x in (6, 70, 134)]
    return rig((12, 4, 6), group(solids), spinning, fans, marks(2, 190, 30, 66, 32, "bright", 3.2), lamp(124, 52, 8))


def cutter():
    """A scoring bridge sweeps across the sheet, then the pieces roll on. 8 x 3 x 6."""
    spinning, frame = rollers(0, 128, 22, 74)
    solids = [*base(8, 6), *frame, box(0, BED - 1, 26, 128, BED, 70, "cyan"),
              *[box(x, 4.6, z, x + 8, 44, z + 6, "white") for x in (50,) for z in (10, 80)],
              box(50, 36, 10, 58, 44, 86, "white"), box(49, 44, 10, 59, 46, 86, "graphite"),
              *cabinet(92, 4.6, 4, 120, 34, 16), *console(100, 22, 4),
              box(0, 4.6, 92, 128, 6, 96, "lamp_amber"), box(12, 4.6, 80, 36, 18, 92, "gray")]
    head = group([box(48, 30, 44, 60, 36, 52, "lamp_amber"), box(53, BED + .4, 47, 55, 30, 49, "steel")],
                 slide((0, 0, 1), curve(2, [(0, -16), (1.2, 20), (2, -16)])), when=RUN)
    parked = group([box(48, 30, 26, 60, 36, 34, "lamp_amber"), box(53, 27, 29, 55, 30, 31, "steel")], when=IDLE)
    return rig((8, 3, 6), group(solids), spinning, head, parked, marks(62, 126, 26, 70, 28, "graphite", 2), lamp(104, 34, 8))


def temperer():
    """A heating box and a bank of quench blowers; panes go in dull and come out clear. 10 x 4 x 5."""
    spinning, frame = rollers(0, 160, 20, 60)
    solids = [*base(10, 5), *frame, box(14, 30, 10, 74, 54, 70, "steel_rivet"), box(13.6, 52, 9.6, 74.4, 56, 70.4, "graphite"),
              *[box(x, 4.6, z, x + 4, 30, z + 4, "gray") for x in (14, 70) for z in (10, 66)],
              # quench hoods
              box(88, 36, 16, 132, 46, 64, "bright"), box(88, BED - 12, 16, 132, BED - 8, 64, "bright"),
              *[box(x, 4.6, z, x + 3, 46, z + 3, "gray") for x in (88, 129) for z in (12, 65)],
              drum("x", (0, 56, 40), 6, (70, 96), "steel", sides=12), box(92, 46, 36, 100, 62, 44, "steel"),
              *cabinet(136, 4.6, 4, 158, 40, 18), *console(142, 28, 4), box(0, 4.6, 76, 160, 6, 80, "lamp_amber"),
              box(108, 46, 30, 128, 64, 50, "white")]
    glow = group([box(18, 36, 9.2, 70, 44, 10.2, "hot", glow=True)], when=RUN)
    cold = group([box(18, 36, 9.2, 70, 44, 10.2, "dull")], when=IDLE)
    panes = group([box(x, BED, 24, x + 22, BED + 1.6, 56, "cyan") for x in (2, 78)],
                  slide((1, 0, 0), curve(3, [(0, 0), (2.2, 52), (3, 52)], ease=True)), swell((78, BED, 40), curve(3, [(0, 1), (2.9, 1), (3, 0)])), when=RUN)
    fan = group([box(109, 54, 29, 127, 56, 30, "graphite"), box(117, 46, 29, 119, 64, 30, "graphite")], spin("z", (118, 55, 29), .8), when=RUN)
    return rig((10, 4, 5), group(solids), spinning, glow, cold, panes, fan, lamp(152, 40, 10))


def polisher():
    """Two polishing heads circle over the sheet under a gantry. 6 x 3 x 5."""
    spinning, frame = rollers(0, 96, 18, 62, pitch=16)
    solids = [*base(6, 5), *frame, box(0, BED - 1, 22, 96, BED, 58, "cyan"),
              *[box(x, 4.6, z, x + 4, 44, z + 4, "white") for x in (16, 76) for z in (8, 68)],
              box(16, 40, 8, 80, 46, 14, "white"), box(16, 40, 66, 80, 46, 72, "white"),
              *[box(x, 40, 14, x + 6, 46, 66, "white") for x in (31, 59)], box(15, 46, 7, 81, 48, 73, "graphite"),
              *cabinet(40, 4.6, 0, 58, 22, 8), box(0, 4.6, 76, 96, 6, 80, "lamp_amber")]
    heads = []
    for x, turn in ((34, 1.2), (62, -1.2)):
        head = [drum("y", (x, 0, 40), 12, (BED + 1, BED + 5), "graphite", sides=16), box(x - 12, BED + 5, 38.5, x + 12, BED + 6.5, 41.5, "lamp_amber"),
                drum("y", (x, 0, 40), 3, (BED + 5, 40), "steel", sides=8)]
        heads += [group(head, spin("y", (x, BED, 40), turn), when=RUN), group(head, when=IDLE)]
    return rig((6, 3, 5), group(solids), spinning, heads, lamp(88, 24, 6))


RIGS = {"glass_soda_kiln": soda_kiln, "glass_pot_kiln": pot_kiln, "glass_batcher": batcher, "glass_melter": melter,
        "glass_float_bath": float_bath, "glass_lehr": lehr, "glass_cutter": cutter, "glass_temperer": temperer, "glass_polisher": polisher}
BLOCKS = {"glass_soda_kiln_t3": "glass_soda_kiln", "glass_pot_kiln_t3": "glass_pot_kiln", "glass_batcher_t4": "glass_batcher",
          "glass_melter_t4": "glass_melter", "glass_float_bath_t4": "glass_float_bath", "glass_lehr_t4": "glass_lehr",
          "glass_cutter_t4": "glass_cutter", "glass_temperer_t4": "glass_temperer", "glass_polisher_t4": "glass_polisher"}
CELLS = "shape"
