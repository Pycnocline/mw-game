"""Long machines of the information age cut into parts that are placed one by one: the grinding mill, the
wire line, the tube mill and the recycling line, with the tanks and tool racks that stand beside them."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, rig, section, slide, spin, swell
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk, grinding_mill, tube_mill, wire_line
from pack_rigs_sorting import recycling_line
from pack_rigs_works import rail
from pack_rigs_yard import drops

RUN = ["run"]


def post(x, z, top=76):
    """A gantry leg for a section whose own legs stayed with its neighbour."""
    return box(x, 1, z, x + 4, top, z + 4, "white")


def grind_feeder():
    """The belt tower that drops ore into the mill's hollow shaft. 2 x 10 x 9."""
    more = [box(0, 0, 0, 8, 1, 144, "gray"), box(0, 1, 27, 8, 1.3, 29, "hazard"), box(0, 132, 54, 8, 136, 98, "vent"), box(0, 138, 66, 10, 142, 86, "graphite", up="belt"), *[box(0, 138, b, 10, 146, b + 2, "steel_rivet") for b in (64, 86)],
            *[box(a, 1, 51, a + 1.6, 134, 53, "brass") for a in (10, 21)], *[box(11.6, 8 * k + 6, 51.4, 21, 8 * k + 7.4, 52.6, "brass") for k in range(16)], *cabinet(4, 1, 104, 30, 56, 142), box(7, 36, 103.4, 27, 50, 104.1, "screen", glow=True), *rail(2, 30, 34, 1)]
    return section(grinding_mill(), -8, 24, group(more), lamp(16, 159, 76))


def grind_cyclone():
    """Slurry is pumped up into a ring of cyclones; coarse grains fall back, fine ones leave over the top. 5 x 9 x 9."""
    mid, reach = (40, 0, 88), 25
    spots = [(40 + reach * math.cos(math.tau * k / 6), 88 + reach * math.sin(math.tau * k / 6)) for k in range(6)]
    pipe = (14, 0, 44)
    still = [
        box(0, 0, 0, 80, 1, 144, "gray"), box(0, 1, 13, 80, 1.3, 15, "hazard"),
        # deck on legs
        *[box(a, 1, b, a + 5, 98, b + 5, "gray") for a in (2, 73) for b in (50, 124)], *[box(2, 94, b, 78, 98, b + 5, "green_rivet") for b in (50, 124)], *[box(a, 94, 50, a + 5, 98, 129, "green_rivet") for a in (2, 73)], *[box(0, 98, b, 80, 99.6, b + w, "vent") for b, w in ((49, 8), (121, 9))], *rail(1, 79, 50, 99.6),
        # cyclones round their manifold
        drum("y", mid, 10, (116, 130), "steel_rivet", "graphite", sides=20), drum("y", mid, 34, (62, 76), "green_rivet", "graphite", hollow=31, sides=28), drum("y", mid, 31.4, (62, 65), "slurry", sides=28), drum("y", mid, 6, (24, 62), "bright", sides=14), drum("y", mid, 15, (134, 138), "bright", sides=20), drum("y", mid, 4, (130, 148), "bright", sides=12),
    ]
    for k, (x, z) in enumerate(spots):
        at = (x, 0, z)
        still += [drum("y", at, 7.4, (104, 122), "red", "graphite", sides=16), *[drum("y", at, 6.6 - 1.5 * n, (97 - 7 * n, 104 - 7 * n), "red", sides=14) for n in range(3)], drum("y", at, 2.6, (122, 136), "bright", sides=10),
                  box(40, 117, 86, 40 + reach - 5, 121, 90, "steel", turn=("y", -60 * k, mid)), box(40, 134, 86.4, 40 + reach, 137, 89.6, "bright", turn=("y", -60 * k, mid))]
    still += [
        # sump and the slurry pump in front, riser to the manifold
        box(30, 1, 26, 76, 5, 70, "steel"), *[box(30, 5, b, 76, 32, b + 3, "steel_rivet") for b in (26, 67)], *[box(a, 5, 29, a + 3, 32, 67, "steel_rivet") for a in (30, 73)], box(33, 5, 29, 73, 27, 67, "slurry"), box(28, 20, 60, 44, 24, 92, "bright"),
        box(4, 1, 20, 26, 5, 60, "graphite"), drum("z", (14, 14, 0), 9, (38, 48), "green", "graphite", sides=18), drum("z", (14, 14, 0), 6.4, (22, 33), "vent", "green", sides=16), drum("x", (0, 12, 44), 3, (22, 32), "bright", sides=12), drum("y", pipe, 3, (22, 128), "bright", sides=12), *[drum("y", pipe, 4, (h, h + 2), "steel", sides=12) for h in (40, 74, 108)], drum("x", (0, 126, 44), 3, (11, 40), "bright", sides=12), drum("z", (40, 126, 0), 3, (41, 80), "bright", sides=12),
        *cabinet(50, 1, 128, 78, 52, 143), *desk(50),
    ]
    shaft = group([drum("z", (14, 14, 0), 2, (33, 38), "bright", sides=8), box(10, 13, 34, 18, 15, 37, "red")], spin("z", (14, 14, 0), .7))
    under = [g for k, (x, z) in enumerate(spots) for g in drops((x, 82, z), 14, 2, .6, 1.3)]
    waves = [group([box(36 + 12 * k, 27, 32 + 9 * (k % 3), 44 + 12 * k, 27.8, 38 + 9 * (k % 3), "slurry")], swell((40 + 12 * k, 27, 35 + 9 * (k % 3)), curve(1.8, [(0, .2), (.9, 1), (1.8, .2)], phase=.5 * k)), when=RUN) for k in range(3)]
    return rig((5, 9, 9), group(still), shaft, under, waves, lamp(75, 98, 53))


def drum_mill():
    """The drum, its bearings, its drive and the sieve at the end. 12 x 9 x 9."""
    return section(grinding_mill(), 24, 216, high=9)


def rod_payoff():
    """A coil of rod turns on its stand. 3 x 3 x 6."""
    return section(wire_line(), 0, 48, group(cabinet(8, 1, 81, 40, 34, 95)), lamp(44, 76, 68), high=3)


def rod_blocks():
    """Five drawing blocks pull the rod thinner and thinner. 8 x 5 x 6."""
    return section(wire_line(), 48, 176, group([post(0, 66), post(124, 66)]))


def rod_spooler():
    """An annealing tube softens the wire before it winds onto a spool. 5 x 4 x 6."""
    return section(wire_line(), 176, 256, lamp(36, 56, 32), high=4)


def strip_uncoiler():
    """A steel coil unrolls into the mill. 3 x 5 x 6."""
    return section(tube_mill(), 0, 48, group([post(0, 70, 72), box(0, 72, 30, 44, 76, 34, "gray"), box(0, 72, 70, 44, 76, 74, "gray"), *cabinet(8, 1, 81, 40, 34, 95)]), lamp(4, 76, 72))


def roll_welder():
    """Four roll stands bend the strip round and a welder closes the seam. 8 x 5 x 6."""
    return section(tube_mill(), 48, 176, group([post(124, 70)]))


def weld_cooler():
    """Sprays cool the welded tube. 2 x 5 x 6."""
    return section(tube_mill(), 176, 208, group([box(0, 1, 82, 32, 40, 95, "green_rivet"), box(4, 12, 81.4, 28, 30, 82.1, "vent")]), lamp(16, 80, 72))


def weld_saw():
    """A saw travels with the tube, cuts it to length and rolls it onto the rack. 5 x 5 x 6."""
    return section(tube_mill(), 208, 288, lamp(38, 79, 72))


def scrap_conveyor():
    """Scrap climbs a belt to the top of the shredder. 6 x 6 x 9."""
    return section(recycling_line(), 0, 96, group([*cabinet(4, 1, 116, 60, 50, 143), box(10, 30, 115.4, 34, 44, 116.1, "screen", glow=True)]), lamp(56, 50, 130), high=6)


def scrap_shredder():
    """Two toothed rotors chew scrap behind an open window. 5 x 9 x 9."""
    return section(recycling_line(), 96, 176, group(cabinet(16, 1, 129, 64, 34, 143)))


def scrap_sorter():
    """Magnets and rotors throw each metal into its own bay. 11 x 9 x 9."""
    return section(recycling_line(), 176, 352, lamp(60, 96, 80))


def slurry_tank():
    """Two stirred tanks mix ground ore with water for the magnet. 5 x 6 x 8."""
    tanks = ((40, 0, 38), (40, 0, 92))
    still = [box(0, 0, 0, 80, 1, 128, "gray"), box(0, 1, 3, 80, 1.3, 5, "hazard"), drum("z", (12, 8, 0), 3, (38, 100), "bright", sides=12), box(0, 5, 62, 14, 12, 70, "steel")]
    stir = []
    for k, at in enumerate(tanks):
        x, _, z = at
        still += [drum("y", at, 24, (1, 5), "graphite", sides=28), drum("y", at, 23, (5, 58), "white", "steel", hollow=21, sides=28), *[drum("y", at, 24, (h, h + 2.4), "steel", sides=28, hollow=22) for h in (18, 38, 56)], drum("y", at, 21.4, (5, 52), "slurry", sides=28), drum("y", at, 23.2, (30, 32), "cyan", sides=28, hollow=22.6, glow=True),
                  box(8, 60, z - 5, 72, 64, z + 5, "green_rivet"), *[box(a, 1, z - 4, a + 5, 60, z + 4, "gray") for a in (6, 69)], box(x - 6, 64, z - 6, x + 6, 78, z + 6, "green"), drum("y", at, 6, (78, 94), "vent", "green", sides=16)]
        stir.append(group([drum("y", at, 2, (50, 64), "bright", sides=10), *[box(x, 50, z - 2, x + 15, 53.4, z + 2, "steel", turn=("y", 90 * n, at)) for n in range(4)]], spin("y", at, 3 - .4 * k), when=RUN))
        still.append(box(x - 13, 50, z - 2, x + 13, 52.2, z + 2, "steel"))
    still += [drum("y", (68, 0, 65), 3, (1, 100), "copper", sides=12), drum("z", (68, 98, 0), 3, (38, 92), "copper", sides=12), *[drum("x", (0, 98, z), 2.4, (54, 70), "copper", sides=10) for z in (38, 92)], *[drum("y", (55, 0, z), 2.4, (88, 100), "copper", sides=10) for z in (38, 92)], *cabinet(4, 1, 118, 30, 50, 127), box(8, 32, 117.4, 26, 44, 118.1, "screen", glow=True)]
    water = [g for _, _, z in tanks for g in drops((55, 88, z), 34, 3, .8, 1.4)]
    return rig((5, 6, 8), group(still), stir, water, lamp(40, 64, 65))


def tool_magazine():
    """A chain of cutting tools turns until the wanted one is at the arm. 3 x 7 x 5."""
    hubs, beat, n_tools, r = ((24, 36), (24, 84)), 8.0, 14, 15
    still = [
        box(0, 0, 0, 48, 1, 80, "gray"), box(0, 1, 3, 48, 1.3, 5, "hazard"), box(3, 1, 30, 45, 108, 66, "white"), box(2, 108, 29, 46, 111, 67, "graphite"), box(3, 104, 29.4, 45, 105.4, 30.1, "cyan", glow=True), box(3, 1, 66, 45, 60, 79, "gray"), box(8, 12, 78.4, 40, 34, 79.2, "vent"),
        *[drum("z", (x, y, 0), 10, (24, 30), "steel", "graphite", sides=20) for x, y in hubs], *[box(24 + s - 1, 36, 26, 24 + s + 1, 84, 29, "graphite") for s in (-r, r)], *[box(a, 1, 8, a + 2, 104, 10, "gray") for a in (1, 45)], box(1, 104, 8, 47, 106, 30, "steel"), *[box(1, h, 8.4, 47, h + 1.4, 9.8, "brass") for h in (24, 100)],
    ]
    # one step of the chain per beat: every tool moves to where the next one stood
    span, arc = 48, math.pi * r
    loop = 2 * (span + arc)

    def place(d):
        d %= loop
        if d < span:
            return 24 + r, 36 + d
        if d < span + arc:
            a = (d - span) / r
            return 24 + r * math.cos(a), 84 + r * math.sin(a)
        if d < 2 * span + arc:
            return 24 - r, 84 - (d - span - arc)
        a = (d - 2 * span - arc) / r
        return 24 - r * math.cos(a), 36 - r * math.sin(a)

    step, tools = loop / n_tools, []
    for k in range(n_tools):
        x, y = place(k * step)
        path = [place(k * step + step * f / 4) for f in range(5)]
        ways = [slide(d, curve(beat / 2, [(0, 0), (2.4, 0), *[(2.4 + .4 * f, p[i] - (x, y)[i]) for f, p in enumerate(path) if f], (beat / 2, path[-1][i] - (x, y)[i])])) for i, d in enumerate(((1, 0, 0), (0, 1, 0)))]
        tools.append(group([drum("z", (x, y, 0), 3.4, (22, 29), "graphite", "steel", sides=10), drum("z", (x, y, 0), 1.6, (12, 22), "bright", sides=8)], *ways, when=RUN))
        tools.append(group([drum("z", (x, y, 0), 3.4, (22, 29), "graphite", "steel", sides=10), drum("z", (x, y, 0), 1.6, (12, 22), "bright", sides=8)], when=["idle", "fault"]))
    arm = group([box(4, 58, 14, 9, 63, 20, "red"), box(2, 56, 18, 11, 65, 30, "green")], slide((0, 0, -1), curve(beat / 2, [(0, 0), (.6, 5), (1.4, 5), (2, 0), (beat / 2, 0)], ease=True)))
    return rig((3, 7, 5), group(still), tools, arm, lamp(24, 106, 20))


RIGS = {f.__name__: f for f in (grind_feeder, drum_mill, grind_cyclone, rod_payoff, rod_blocks, rod_spooler, strip_uncoiler, roll_welder, weld_cooler, weld_saw, scrap_conveyor, scrap_shredder, scrap_sorter, slurry_tank, tool_magazine)}
BLOCKS = {"crusher_t5": "drum_mill", "wire_drawer_t5": "rod_blocks", "former_t5": "roll_welder", "recycler_t5": "scrap_shredder",
          **{k: k for k in ("grind_feeder", "grind_cyclone", "rod_payoff", "rod_spooler", "strip_uncoiler", "weld_cooler", "weld_saw", "scrap_conveyor", "scrap_sorter", "slurry_tank", "tool_magazine")}}
CELLS = "spun"
