"""The campfire and its coloured flames: one model, one flame tile per colour.

Colours follow `mw_sandbox::campfire::FLAMES`; the light itself is set by the game.
"""
from pack_palette import TILE, centered, h, new_tile

# Dark, middle and bright tone of each flame; the plain fire has no suffix.
FLAMES = {
    "": ((226, 84, 24), (255, 154, 48), (255, 226, 132)),
    "_copper": ((22, 150, 62), (64, 226, 92), (200, 255, 176)),
    "_tin": ((62, 96, 214), (122, 168, 255), (222, 236, 255)),
    "_zinc": ((14, 150, 156), (52, 226, 214), (196, 255, 244)),
    "_iron": ((222, 134, 10), (255, 208, 48), (255, 250, 190)),
    "_nickel": ((158, 168, 190), (222, 230, 244), (255, 255, 255)),
}


def _flame(tones):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            heat = y / (TILE - 1) + centered(h(x, y // 2, 131), 0.5) - abs(x - 7.5) * 0.05
            img.putpixel((x, y), (*tones[2 if heat > 0.62 else 1 if heat > 0.22 else 0], 255))
    return img


def campfire_tiles():
    return {"campfire_flame" + key: _flame(tones) for key, tones in FLAMES.items()}


def _box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def _model(flame):
    stones = [_box(lo, hi, "rubble") for lo, hi in (
        ([5, 0, 0], [11, 3, 3]), ([5, 0, 13], [11, 3, 16]), ([0, 0, 5], [3, 3, 11]), ([13, 0, 5], [16, 3, 11]),
        ([2, 0, 2], [5, 2, 5]), ([11, 0, 2], [14, 2, 5]), ([2, 0, 11], [5, 2, 14]), ([11, 0, 11], [14, 2, 14]))]
    logs = [_box([3, 0, 5], [13, 2, 7], "log_side"), _box([3, 0, 9], [13, 2, 11], "log_side"),
            _box([5, 2, 3], [7, 4, 13], "log_side"), _box([9, 2, 3], [11, 4, 13], "log_side")]
    # Separate tongues of uneven height, the tallest in the middle.
    fire = [{**_box(lo, hi, flame), "flame": True} for lo, hi in (
        ([6.5, 4, 6.5], [9.5, 13, 9.5]), ([7, 13, 7], [8.5, 16, 8.5]),
        ([4.5, 3, 5.5], [6.5, 9, 7.5]), ([5, 9, 6], [6, 11, 7]), ([9.5, 3, 8.5], [11.5, 10, 10.5]),
        ([10, 10, 9], [11, 12.5, 10]), ([8.5, 3, 4.5], [10.5, 7.5, 6.5]), ([5.5, 3, 9.5], [7.5, 8, 11.5]))]
    return stones + logs + fire


def campfire_blocks():
    """Entries without the base: prefix."""
    return {"campfire" + key: {"model": "faces", "render": "cutout", "faces": {"all": "campfire_flame" + key},
                               "parts": {"boxes": _model("campfire_flame" + key)}} for key in FLAMES}
