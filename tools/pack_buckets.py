"""Fluid bucket icons: a steel pail with a liquid surface. The liquid colors
are data, so a new fluid needs one table row and no new drawing code."""
from pack_palette import RAMPS, new_tile

FLUIDS = {
    "bucket_water": ("#2f7fd8", "#5aa8ee", "#a8d4ff"),
    "bucket_lava": ("#b02a08", "#f06a18", "#ffd070"),
    "bucket_hydrogen": ("#58c8d8", "#8ee4ee", "#d4f8fc"),
    "bucket_oxygen": ("#8aa8e0", "#b8cef0", "#eef4ff"),
    "bucket_crude_oil": ("#14100c", "#2a2218", "#5a4a34"),
    "bucket_residue_k3": ("#2a1410", "#4a2418", "#7a4a30"),
    "bucket_heavy_oil": ("#3a2410", "#6a4018", "#a8702c"),
    "bucket_bitumen": ("#08080a", "#16161a", "#34343c"),
    "bucket_naphtha": ("#c8a84a", "#e6cc6a", "#fff0a8"),
}


def _rgba(hex_color):
    h = hex_color.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4)) + (255,)


def bucket(dark=None, mid=None, light=None):
    """Without liquid colors this is the empty pail: the same steel body, dark inside."""
    img, steel = new_tile(), RAMPS["steel"]
    for y in range(5, 14):  # tapered body, wider at the rim
        inset = (y - 5) // 4
        for x in range(3 + inset, 13 - inset):
            edge = x in (3 + inset, 12 - inset)
            img.putpixel((x, y), steel[1] if edge else steel[3] if y < 7 else steel[2])
    if dark is None:  # empty: a shadowed opening under the rim
        for x in range(4, 12):
            img.putpixel((x, 6), steel[0])
            img.putpixel((x, 7), steel[1])
    else:
        for x in range(4, 12):  # liquid surface just below the rim
            img.putpixel((x, 6), _rgba(light))
            img.putpixel((x, 7), _rgba(mid))
        for x in range(4, 12):
            img.putpixel((x, 8), _rgba(dark))
    for x in range(2, 14):  # rim
        img.putpixel((x, 5), steel[4])
    for x, y in ((3, 4), (4, 3), (5, 2), (6, 2), (9, 2), (10, 2), (11, 3), (12, 4)):  # handle
        img.putpixel((x, y), steel[3])
    return img


def bucket_icons():
    return {"bucket": bucket(), **{k: bucket(*v) for k, v in FLUIDS.items()}}
