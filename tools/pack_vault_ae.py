"""Storage network terminals and drive bays: a dark steel shell with glowing cyan parts.

Terminals (hub core, stock and swap screens, task monitor) get a recessed
screen that is mostly lit cyan with a few bright key blocks; the rack gets
rows of drive bays, each with one cyan status dot. Both sit in a charcoal shell
with a one unit dark outline so the lit parts are the only bright thing on the
face. Drawn at any tile size in 16 x 16 design units."""
from pack_surface import Panel
from pack_palette import RAMPS

HULL, STEEL, GLOW = RAMPS["hull"], RAMPS["steel"], RAMPS["glow"]
OUT = (14, 18, 26, 255)
TERMINALS = ("hub_core", "screen_stock", "screen_swap", "proc_monitor")
# The hand terminals are told apart by the colour of a wide strip under the glass.
DESKS = ("term", "term_craft", "term_card", "term_fluid", "term_feed", "term_roster", "term_secure")
BAYS = ("rack", "cell_bench")


def _shell(size):
    c = Panel(size)
    c.rect(0, 0, 16, 16, OUT)
    c.gradient(1, 1, 15, 15, STEEL[1], HULL[3])
    c.rect(1, 1, 15, 2, STEEL[3])
    c.rect(1, 1, 2, 15, STEEL[2])
    c.rect(14, 2, 15, 15, HULL[1])
    c.rect(2, 14, 15, 15, HULL[1])
    return c


def terminal(size, strip=None):
    c = _shell(size)
    c.rect(2, 2, 14, 11, OUT)  # bezel and the lit glass
    c.gradient(3, 3, 13, 10, GLOW[3], GLOW[2])
    for r in range(2):
        for k in range(3):  # key blocks
            c.rect(4 + 2.4 * k, 4 + 2.2 * r, 5.6 + 2.4 * k, 5.4 + 2.2 * r, GLOW[4])
    c.rect(11.4, 4, 12.4, 8.6, GLOW[4])
    c.rect(4, 8.6, 10, 9.6, GLOW[4])
    c.screens.append((3, 3, 13, 10))
    c.rect(4, 12, 12, 13, OUT)
    c.rect(4, 12, 12 if strip else 6, 13, strip or GLOW[3])
    c.bloom(0.6)
    return c.image()


def bays(size):
    c = _shell(size)
    for row in range(4):
        y = 2.5 + 3 * row
        for col in range(2):
            x = 2.5 + 5.5 * col
            c.rect(x, y, x + 5, y + 2.2, OUT)
            c.rect(x + 0.5, y + 0.5, x + 4.5, y + 1.7, HULL[2])
            c.rect(x + 0.5, y + 0.5, x + 4.5, y + 0.9, STEEL[2])
            c.rect(x + 3.4, y + 0.6, x + 4.2, y + 1.4, GLOW[4])
    c.bloom(0.5)
    return c.image()


def casing_side(size):
    """Side of the dark devices: the same shell with a short row of vent slots."""
    c = _shell(size)
    for k in range(4):
        c.rect(4, 5 + 2 * k, 12, 6 + 2 * k, OUT)
    return c.image()


def casing_top(size):
    c = _shell(size)
    c.rect(3, 3, 13, 13, OUT)
    c.gradient(4, 4, 12, 12, STEEL[1], HULL[2])
    return c.image()


def ae_blocks(blocks):
    """Point the sides and top of every restyled device at the dark casing, so they match the front."""
    for k in TERMINALS + DESKS + BAYS:
        faces = blocks.get(f"vault_{k}", {}).get("faces")
        if faces:
            faces.update(side="vault_side_ae", up="vault_top_ae", down="vault_top_ae")


def ae_fronts(size, strips):
    """`{key: image}` of the storage network faces this module restyles (keys are tile names without `_front`).

    `strips` gives the strip colour of each hand terminal in `DESKS`."""
    out = {f"vault_{k}_front": terminal(size) for k in TERMINALS}
    out.update({f"vault_{k}_front": terminal(size, strips[k]) for k in DESKS})
    out.update({f"vault_{k}_front": bays(size) for k in BAYS})
    out["vault_side_ae"] = casing_side(size)
    out["vault_top_ae"] = casing_top(size)
    return out
