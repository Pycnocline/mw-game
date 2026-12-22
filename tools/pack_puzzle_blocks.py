"""Shapes of the vault puzzle blocks: circuit wires (four turns), source, lamps (unlit, lit, broken).

Mirrors `mw_mod_blocks::puzzles`: every wire key has its placeholder-stage id (turn 0) and `_r1` to `_r3`
appended at the end of the block table, and the lamp has an appended `_lit` twin. Boxes are in 1/16 units,
multiples of 0.5 (the world stores 1/32), flat on the cell floor. Openings follow `circuit::Piece`: north is
the z=0 side, east is +x, and each turn rotates clockwise seen from above, (x, z) -> (16 - z, x).
"""

METAL, WIRE, UNLIT, LIT = "metal_block", "wire_strip", "lamp_off", "lamp_glow"


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def entry(boxes, tex, render="cutout", light=None):
    # The shells are factory placeholders and the `blocks` pack ships with the factory group.
    out = {"feature": "factory", "model": "faces", "render": render, "faces": {"all": tex}, "parts": {"boxes": boxes}}
    if light:
        out["light"] = {"color": "#ffd88a", "level": light}
    return out


# Arms of a wire in its turn-0 pose, as (x0, z0, x1, z1) footprints.
NORTH, EAST = (6, 0, 10, 10), (6, 6, 16, 10)
SOUTH, WEST = (6, 6, 10, 16), (0, 6, 10, 10)
ARMS = {
    "vault_wire_straight": [NORTH, SOUTH],
    "vault_wire_corner": [NORTH, EAST],
    "vault_wire_tee": [NORTH, EAST, WEST],
    "vault_wire_cross": [NORTH, EAST, SOUTH, WEST],
}


def turn(foot, times):
    x0, z0, x1, z1 = foot
    for _ in range(times % 4):
        x0, z0, x1, z1 = 16 - z1, x0, 16 - z0, x1
    return x0, z0, x1, z1


def wire(key, rot):
    boxes = [box([a, 0, b], [c, 2, d], WIRE) for a, b, c, d in (turn(f, rot) for f in ARMS[key])]
    return entry(boxes, WIRE)


def source():
    return entry([box([2, 0, 2], [14, 2, 14], METAL), box([5, 2, 5], [11, 9, 11], LIT)], METAL)


def lamp(lit):
    glow = LIT if lit else UNLIT
    return entry([box([3, 0, 3], [13, 2, 13], METAL), box([5, 2, 5], [11, 10, 11], glow)], glow, light=10 if lit else None)


def broken_lamp():
    return entry([box([3, 0, 3], [13, 2, 13], METAL), box([6, 2, 6], [10, 5, 10], UNLIT)], UNLIT)


def puzzle_blocks():
    """Entries without the base: prefix."""
    out = {}
    for key in ARMS:
        out[key] = wire(key, 0)
        if key != "vault_wire_cross":  # a cross looks the same after every turn
            for r in (1, 2, 3):
                out[f"{key}_r{r}"] = wire(key, r)
    out["vault_source"] = source()
    out["vault_lamp"] = lamp(False)
    out["vault_lamp_lit"] = lamp(True)
    out["vault_lamp_broken"] = broken_lamp()
    return out
