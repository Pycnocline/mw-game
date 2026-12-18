"""Heavy-industry machine fronts: the tier-2 fractionating column, the cooling
rack, the tier-2 cooler and the tier-1 smelting furnace controller. Same casing,
window and status helpers as the other machines, so the family stays consistent."""
from pack_machines import AMBER, GLOW, HULL, STEEL, TEAL, casing, side_port, status, window
from pack_palette import RAMPS

EMBER = RAMPS["copper"]
FROST = RAMPS["frost"]
FLUID_PORTS = {"fractionator_t2", "fractionator_t3", "cooler_t2"}  # sides show a fluid port


def _fractionator(size, trays):
    """A tall column: stacked trays and draw-off pipes in cool amber. More trays and
    a wider column mark the higher tier."""
    c = casing(size, "front", AMBER)
    window(c, 3, 2, 13, 12)
    half = 2 if trays <= 3 else 3
    c.rect(8 - half, 3, 8 + half, 11, STEEL[3])
    c.rect(8 - half, 3, 9 - half, 11, STEEL[4])
    step = 8 / (trays + 1)
    for i in range(1, trays + 1):
        c.rect(8 - half, 3 + step * i - 0.25, 8 + half, 3 + step * i + 0.25, HULL[1])
    for i, col in enumerate((AMBER[3], GLOW[3], AMBER[2], GLOW[2], AMBER[4])[:max(2, trays - 1)]):
        y = 3.5 + i * 8 / max(2, trays - 1) * 0.9
        c.rect(8 + half, y, 13, y + 0.5, col)
        c.rect(12.5, y, 13, y + 1.5, col)
    status(c, 13, AMBER)
    c.bloom()
    return c


def front_fractionator(size):
    return _fractionator(size, 3)


def front_fractionator_t3(size):
    return _fractionator(size, 5)


def front_cooling_rack(size):
    """Vertical fins in a frame, a cyan glow between them."""
    c = casing(size, "front", GLOW)
    window(c, 3, 3, 13, 12)
    for x in range(4, 12, 2):
        c.rect(x, 4, x + 1, 11, STEEL[3])
        c.rect(x + 1, 4, x + 2, 11, GLOW[2])
    c.rect(4, 11, 12, 12, HULL[1])
    c.bloom()
    return c


def front_cooler(size):
    """A fan disc with four blades and a frost-blue core."""
    c = casing(size, "front", FROST)
    window(c, 3, 3, 13, 12)
    c.rect(7, 5, 9, 10, STEEL[3])
    c.rect(5, 7, 11, 8, STEEL[3])
    c.rect(7, 7, 9, 8, FROST[4])
    c.poly([(6, 5), (8, 6), (6, 7)], FROST[3])
    c.poly([(10, 10), (8, 9), (10, 8)], FROST[3])
    status(c, 13, FROST)
    c.bloom()
    return c


def front_smelter(size):
    """A furnace mouth with an ember glow under an arched lintel."""
    c = casing(size, "front", EMBER)
    window(c, 3, 4, 13, 12)
    c.rect(4, 5, 12, 6, STEEL[2])
    c.rect(5, 7, 11, 11, EMBER[1])
    c.rect(6, 8, 10, 11, EMBER[3])
    c.rect(7, 9, 9, 11, RAMPS["amber"][4])
    status(c, 13, EMBER)
    c.bloom()
    return c


FRONTS = {
    "fractionator_t2": (front_fractionator, AMBER), "fractionator_t3": (front_fractionator_t3, AMBER), "cooling_rack": (front_cooling_rack, GLOW),
    "cooler_t2": (front_cooler, FROST), "smelting_furnace_t1": (front_smelter, EMBER),
}


def heavy_machine_tiles(size=16):
    tiles = {}
    for name, (front, trim) in FRONTS.items():
        tiles[name + "_front"] = front(size).image()
        tiles[name + "_side"] = (side_port(size, trim) if name in FLUID_PORTS else casing(size, "side", trim)).image()
        tiles[name + "_top"] = casing(size, "top").image()
    return tiles
