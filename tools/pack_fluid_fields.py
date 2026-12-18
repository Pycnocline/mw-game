"""Fluid-field art: two ground markers (gas vent, spring) and three survey icons
(crude oil, light gas, water). Colors match the fluid bucket icons. Crude oil has
no ground marker by design: it is found by survey only."""
from pack_palette import RAMPS, TILE, new_tile

SLATE, WATER, QUARTZ, HULL = RAMPS["slate"], RAMPS["water"], RAMPS["quartz"], RAMPS["hull"]
FLUID_COLORS = {  # dark, mid, light per fluid; shared with the survey icons
    "crude_oil": ((20, 16, 12, 255), (42, 34, 24, 255), (90, 74, 52, 255)),
    "light_gas": ((120, 150, 170, 255), (170, 205, 220, 255), (232, 246, 255, 255)),
    "water": ((47, 127, 216, 255), (90, 168, 238, 255), (168, 212, 255, 255)),
}
MARKERS = ("gas_vent", "spring")  # block names without the namespace


def _mound(img, hole):
    for y in range(10, 16):
        inset = max(0, 3 - (y - 10))
        for x in range(2 + inset, 14 - inset):
            edge = x in (2 + inset, 13 - inset)
            img.putpixel((x, y), SLATE[1] if edge or y == 15 else SLATE[3] if y < 12 else SLATE[2])
    for x, y in hole:
        img.putpixel((x, y), SLATE[0])


def gas_vent():
    img = new_tile()
    _mound(img, [(6, 10), (7, 10), (8, 10), (9, 10), (7, 11), (8, 11)])
    wisp = FLUID_COLORS["light_gas"]
    for i, (x, y) in enumerate(((7, 9), (8, 8), (8, 7), (7, 6), (7, 5), (8, 4), (9, 3), (8, 2))):
        a = 210 - i * 18  # fades with height
        img.putpixel((x, y), wisp[2][:3] + (a,))
        img.putpixel((x + 1, y), wisp[1][:3] + (a - 40,))
    for x, y in ((6, 6), (10, 4), (6, 3)):
        img.putpixel((x, y), wisp[2][:3] + (110,))
    return img


def spring():
    img = new_tile()
    _mound(img, [])
    for x in range(5, 11):
        img.putpixel((x, 11), WATER[2])
    for x in range(5, 11):
        img.putpixel((x, 12), WATER[1] if x % 2 else WATER[3])
    for x, y in ((7, 8), (9, 6), (8, 9)):  # bubbling droplets
        img.putpixel((x, y), WATER[4])
        img.putpixel((x, y + 1), WATER[3])
    return img


def _disc():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            d = (x - 7.5) ** 2 + (y - 7.5) ** 2
            if d < 49:
                img.putpixel((x, y), HULL[0] if d > 36 else HULL[1])
    return img


def survey_icon(fluid):
    dark, mid, light = FLUID_COLORS[fluid]
    img = _disc()
    if fluid == "light_gas":  # three stacked wisps
        for y, xs in ((5, range(5, 9)), (8, range(7, 12)), (11, range(5, 10))):
            for x in xs:
                img.putpixel((x, y), light)
                img.putpixel((x, y + 1), mid)
        return img
    for y, half in zip(range(3, 13), (1, 1, 2, 2, 3, 3, 4, 4, 4, 3)):  # a drop: point on top, round belly
        for x in range(8 - half, 8 + half):
            lit = x < 8 - half + 2 and y > 6
            img.putpixel((x, y), light if lit else dark if y > 10 else mid)
    if fluid == "crude_oil":  # amber rim marks it as a hydrocarbon
        for x in range(5, 11):
            img.putpixel((x, 13), RAMPS["amber"][3])
    return img


def fluid_field_tiles():
    return {"gas_vent": gas_vent(), "spring": spring()}


def survey_icons():
    return {"survey_" + f: survey_icon(f) for f in FLUID_COLORS}


def fluid_field_blocks():
    """Cross-model markers. They are hints only: nothing here makes them resources."""
    return {m: {"model": "cross", "render": "cutout", "texture": m} for m in MARKERS}
