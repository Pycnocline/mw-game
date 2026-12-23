"""Real shapes of the openable blocks (doors, hatches, fence gates, sliding and shutter doors, bars, curtain).

Mirrors `mw_mod_blocks::OPENABLES`: every key has a closed look (the id registered since the placeholder
stage) and an `_open` look (appended at the end of the block table). Boxes are in 1/16 units, multiples of
0.5 (the world stores 1/32), drawn on the north side; the open state swings or slides the leaf against the
west wall. Every leaf names its own tile from `pack_fittings`.
Collision comes from the same boxes, so a door is a thin slab and never a full cell.
"""

WOOD_BAR, STEEL_BAR = "ladder_rail", "bar_steel"


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def entry(boxes, tex, render="cutout"):
    # The shells are factory placeholders and the `blocks` pack ships with the factory group.
    return {"feature": "factory", "model": "faces", "render": render, "faces": {"all": tex}, "parts": {"boxes": boxes}}


def door(tex, open_):
    if open_:  # leaf swung flat against the west side, handle on the free edge
        return entry([box([0, 0, 0], [3, 16, 16], tex), box([0, 7, 12], [4.5, 9, 14], STEEL_BAR)], tex)
    return entry([box([0, 0, 0], [16, 16, 3], tex), box([12, 7, 3], [14, 9, 4.5], STEEL_BAR)], tex)


def hatch(tex, open_):
    if open_:  # raised against the back wall
        return entry([box([0, 0, 0], [16, 16, 3], tex), box([6, 0, 3], [10, 2, 4.5], STEEL_BAR)], tex)
    return entry([box([0, 0, 0], [16, 3, 16], tex), box([6, 3, 12], [10, 4.5, 14], STEEL_BAR)], tex)


def fence_gate(tex, open_):
    posts = [box([0, 0, 6], [2, 16, 10], tex), box([14, 0, 6], [16, 16, 10], tex)]
    if open_:  # rails swung to the west post
        return entry(posts + [box([0, 4, 0], [2, 7, 6], tex), box([0, 10, 0], [2, 13, 6], tex)], tex)
    return entry(posts + [box([2, 4, 7], [14, 7, 9], tex), box([2, 10, 7], [14, 13, 9], tex)], tex)


def bars(tex, open_):
    xs = (0, 2, 4) if open_ else (1, 5, 9, 13)  # open: the grille is pushed together on the west side
    rails = [(0, 4)] if open_ else [(0, 16)]
    out = [box([x, 0, 7], [x + 2, 16, 9], tex) for x in xs]
    for lo, hi in rails:
        out += [box([lo, 0, 7], [hi, 2, 9], tex), box([lo, 14, 7], [hi, 16, 9], tex)]
    return entry(out, tex)


def sliding(tex, open_):
    if open_:  # slid into the west wall
        return entry([box([0, 0, 6], [4, 16, 10], tex)], tex)
    return entry([box([0, 0, 6], [16, 16, 10], tex), box([6, 6, 10], [10, 10, 11], STEEL_BAR)], tex)


def shutter(tex, open_):
    if open_:  # rolled up under the lintel
        return entry([box([0, 12, 4], [16, 16, 12], tex)], tex)
    slats = [box([0, y, 6], [16, y + 3, 10], tex) for y in (0, 4, 8, 12)]
    return entry(slats, tex)


def curtain(tex, open_):
    if open_:  # gathered at both sides, never blocks movement
        return entry([box([0, 0, 6], [4, 16, 10], tex), box([12, 0, 6], [16, 16, 10], tex)], tex)
    return entry([box([0, 0, 7], [16, 16, 9], tex)], tex)


def saloon(tex):
    """Half-height double swing door, one pair of leaves; it has no state and does not block movement."""
    return entry([box([0, 0, 7], [8, 8, 9], tex), box([8, 0, 7], [16, 8, 9], tex)], tex)


# key -> (builder, tile); order mirrors `mw_mod_blocks::OPENABLES`.
OPENABLES = {
    "door_wood": (door, "door_wood_leaf"), "door_steel": (door, "door_steel_leaf"),
    "hatch_wood": (hatch, "hatch_wood"), "hatch_steel": (hatch, "door_steel_leaf"),
    "fence_gate_wood": (fence_gate, WOOD_BAR), "fence_gate_steel": (fence_gate, STEEL_BAR),
    "door_bars": (bars, STEEL_BAR), "door_sliding": (sliding, "door_paper"),
    "door_shutter": (shutter, "louver"), "curtain": (curtain, "curtain_cloth"),
    "cleanroom_door": (sliding, "tech_pearl_machine_door_frost"),
}


def door_blocks():
    """Entries without the base: prefix: closed key, `<key>_open`, and the stateless saloon door."""
    out = {}
    for key, (build, tex) in OPENABLES.items():
        out[key] = build(tex, False)
        out[key + "_open"] = build(tex, True)
    base = ("fence_gate_wood", "hatch_wood", "curtain")
    for key in [k for name in base for k in (name, name + "_open")]:  # part of the survival base
        del out[key]["feature"]
    for key in ("curtain", "curtain_open"):  # cloth: rain leaves it damp, never under water
        out[key]["soaks"] = "cloth"
    out["door_saloon"] = saloon("louver")
    return out
