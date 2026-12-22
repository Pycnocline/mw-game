"""The refuelling bridge that turns on the round rim of the pool core.

The rig fills the box above the fuel racks of the blueprint in `crates/mw-structure/src/power_plants/pool.rs`:
19 blocks square around the middle of the pool, from the top of the racks to three blocks above the rim. The
fuel ports are on the south side. One loop is one trip: take a fresh assembly at the ports, carry it under water
to the racks, bring a spent one back."""
from pack_rig_kit import box, curve, drum, group, rig, shown, slide, swing

SIZE = (19, 14, 19)
MID = 152  # middle of the pool on both axes
RIM = 176  # top of the pool rim
TRIP = 24  # seconds a trip; `client/play/src/rig_stands/cranes.rs` plays whole trips
REACH = 146  # half the bridge, resting on the rim
PORT, RACK = 104, 40  # how far from the middle the mast stands at the ports and over the racks
TURN = 110  # degrees from the ports to the rack being served

ROUND = [(0, 0), (4, 0), (8, 1), (15, 1), (19, 0), (TRIP, 0)]
DIP = [(0, 0), (2, -20), (4, 0), (8, 0), (11, -60), (12, -60), (15, 0), (19, 0), (21, -20), (22, -20), (TRIP, 0)]
PIVOT = (MID, 0, MID)


def scaled(keys, by):
    return curve(TRIP, [(t, v * by) for t, v in keys], ease=True)


def turning():
    return swing("y", PIVOT, scaled(ROUND, TURN))


def running():
    """The trolley's way along the bridge: from the ports in towards the racks."""
    return slide((0, 0, 1), scaled(ROUND, RACK - PORT))


def bridge():
    a, b = MID - REACH, MID + REACH
    out = []
    for x in (MID - 24, MID + 18):
        out += [box(x, RIM + 8, a, x + 6, RIM + 20, b, "hazard"), box(x - 1, RIM + 20, a, x + 7, RIM + 22, b, "gray")]
        out += [box(x + 2, RIM + 22, z, x + 3.4, RIM + 38, z + 1.4, "brass") for z in range(a + 2, b, 40)]
        out.append(box(x + 2, RIM + 36.6, a, x + 3.4, RIM + 38, b, "brass"))
    for z in (a, b - 12):
        out.append(box(MID - 34, RIM + 5, z, MID + 34, RIM + 14, z + 12, "steel_rivet"))
        out += [drum("z", (x, RIM + 5, 0), 5, (z + 3, z + 9), "graphite", cap="bright", sides=12) for x in (MID - 26, MID + 26)]
    return group(out, turning())


def trolley():
    z = MID + PORT
    body = [box(MID - 26, RIM + 22, z - 16, MID + 26, RIM + 27, z + 16, "steel_rivet"),
            box(MID - 22, RIM + 27, z - 12, MID - 8, RIM + 38, z + 12, "white"),
            box(MID + 9, RIM + 27, z - 9, MID + 21, RIM + 35, z + 9, "vent_white"),
            drum("y", (MID, 0, z), 7, (84, RIM + 40), "bright", cap="graphite", sides=12)]
    return group(body, running(), turning())


def lowered(solids, *first):
    return group(solids, *first, slide((0, 1, 0), scaled(DIP, 1)), running(), turning())


def grab():
    z = MID + PORT
    return lowered([drum("y", (MID, 0, z), 4.5, (84, 150), "steel", sides=10), box(MID - 7, 80, z - 7, MID + 7, 85, z + 7, "graphite")])


def assembly(tex, glow, start, end):
    """A bundle of rods held by the grab between two moments of the trip."""
    z = MID + PORT
    rods = [box(MID + x - 1.6, 26, z + d - 1.6, MID + x + 1.6, 78, z + d + 1.6, tex, glow=glow) for x in (-4, 0, 4) for d in (-4, 0, 4)]
    ends = [box(MID - 6.5, y, z - 6.5, MID + 6.5, y + 3, z + 6.5, "steel") for y in (24, 77)]
    return lowered(rods + ends, shown((MID, 52, z), TRIP, start, end))


def refuel_bridge():
    return rig(SIZE, bridge(), trolley(), grab(), assembly("copper", False, 2, 11.5), assembly("cyan", True, 11.5, 21.5))


RIGS = {"refuel_bridge": refuel_bridge}
# a moving part of a finished power plant, placed by `client/play/src/rig_stands/spectacles.rs`
LOOSE = ("refuel_bridge",)
