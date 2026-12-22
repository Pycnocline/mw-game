"""The rotor inside the grand turbine set: one shaft and three double-flow stages of blades.

The rig fills the box of the blueprint in `crates/mw-structure/src/power_plants/grand_turbine.rs`: nine blocks
wide and high around the axis, 54 long, the controller at the north end. The casing is made of blocks, so only
the parts that turn are drawn here; they show through the glass blocks of the three low-pressure casings."""
from pack_rig_kit import box, drum, group, rig, spin

B = 16  # one block
SIZE = (9, 9, 54)
AXIS = (72, 72, 0)
STAGES = (17, 27, 37)  # first block of each low-pressure casing
PERIOD = 1.6  # seconds a turn at full power; slow enough that the blades do not seem to run backwards
WHEELS = ((1.6, 54), (2.5, 48), (3.5, 41), (4.5, 48), (5.4, 54))  # blocks into the casing, blade tip radius
BLADES, ROOT = 20, 22


def wheel(z, tip):
    """A disc with a ring of blades; every fifth one is copper so the eye can follow the turning."""
    x, y, _ = AXIS
    out = [drum("z", AXIS, ROOT + 1, (z - 3, z + 3), "steel", cap="gray", sides=16)]
    for n in range(BLADES):
        tex = "copper" if n % 5 == 0 else "bright"
        out.append(box(x + ROOT, y - 2.2, z - 2, x + tip, y + 2.2, z + 2, tex, turn=("z", n * 360 / BLADES, AXIS)))
    return out


def rotor():
    shaft = [drum("z", AXIS, 9, (16 * B, 47 * B), "steel", sides=12)]
    shaft += [drum("z", AXIS, 14, ((a + 1.2) * B, (a + 5.8) * B), "graphite", sides=12) for a in STAGES]
    wheels = [s for a in STAGES for z, tip in WHEELS for s in wheel((a + z) * B, tip)]
    return rig(SIZE, group(shaft + wheels, spin("z", AXIS, PERIOD)))


RIGS = {"turbine_rotor": rotor}
# a moving part of a finished power plant, placed by `client/play/src/rig_stands/spectacles.rs`
LOOSE = ("turbine_rotor",)
