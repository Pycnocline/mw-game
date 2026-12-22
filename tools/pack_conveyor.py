"""Conveyor belt, mechanical arm and quarry, four ways each, as boxes in 1/16 units.

Mirrors the `conveyor`, `robot_arm` and `quarry` families in `mw_machine::machine_blocks`. The first
variant carries toward +z; each next one is a quarter turn clockwise seen from above. Cargo
rides at half height, so the arm leaves the middle open. Final art is the art owner's.
"""

WAYS = ("", ":east", ":south", ":west")


def _turn(lo, hi, turns):
    for _ in range(turns):
        lo, hi = [16 - hi[2], lo[1], lo[0]], [16 - lo[2], hi[1], hi[0]]
    return lo, hi


def _family(name, boxes, tex):
    out = {}
    for turns, way in enumerate(WAYS):
        parts = []
        for lo, hi, face in boxes:
            a, b = _turn(lo, hi, turns)
            parts.append({"from": a, "to": b, "faces": {"all": face}})
        out[name + way] = {"feature": "factory", "model": "faces", "render": "cutout",
                           "faces": {"all": tex}, "parts": {"boxes": parts}}
    return out


def conveyor_models():
    """Entries without the base: prefix."""
    belt = [([x, 0, z], [x + 2, 4, z + 2], "iron_block") for x in (1, 13) for z in (1, 13)]
    belt += [([2, 4, 0], [14, 6, 16], "coal_block"),
             ([0, 3, 0], [2, 7, 16], "iron_block"), ([14, 3, 0], [16, 7, 16], "iron_block")]
    # A chevron pointing the way the cargo goes.
    belt += [([4, 6, 5], [6, 7, 7], "planks"), ([10, 6, 5], [12, 7, 7], "planks"),
             ([6, 6, 7], [10, 7, 10], "planks")]
    arm = [([1, 0, 1], [15, 3, 15], "iron_block"),
           ([0, 3, 6], [2, 14, 10], "iron_block"), ([14, 3, 6], [16, 14, 10], "iron_block"),
           ([2, 12, 7], [14, 14, 9], "planks"), ([7, 14, 2], [9, 16, 15], "iron_block"),
           ([7, 11, 12], [9, 14, 14], "coal_block"), ([5, 10, 12], [11, 11, 14], "iron_block")]
    # Four legs, a deck and a drill hanging through the middle; the chute points forward.
    quarry = [([x, 0, z], [x + 3, 10, z + 3], "iron_block") for x in (0, 13) for z in (0, 13)]
    quarry += [([0, 10, 0], [16, 13, 16], "planks"), ([5, 13, 5], [11, 16, 11], "iron_block"),
               ([7, 2, 7], [9, 10, 9], "iron_block"), ([6, 0, 6], [10, 2, 10], "coal_block"),
               ([6, 7, 11], [10, 10, 16], "iron_block")]
    return {**_family("conveyor", belt, "iron_block"), **_family("robot_arm", arm, "iron_block"),
            **_family("quarry", quarry, "iron_block")}
