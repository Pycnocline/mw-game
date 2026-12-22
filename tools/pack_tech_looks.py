"""Surfaces of the machine family: five materials, seven forms, one sign per function.

A look is `(material, form, sign, color, tier)`. The material says where the block belongs
(pearl workshop machines, hull multiblock parts, timber farm gear, stone altars, brass
steam gear), the sign says what it does, the color says what it handles. The tier shows
twice: as corner guards in the tier color, and as lit pips under the window that can be
counted. Equal looks share one tile, so tiers cost few textures."""
from PIL import Image

from pack_canvas import Canvas
from pack_glyphs import sign_image
from pack_palette import RAMPS, h, vnoise
from pack_surface import Panel, casing, window
from pack_tubes import LOOK

HULL, STEEL, WOOD, BARK = RAMPS["hull"], RAMPS["steel"], RAMPS["wood"], RAMPS["bark"]
BASALT, COPPER = RAMPS["basalt"], RAMPS["copper"]
# material -> (outline, lit edge, face, face lower half, shaded edge)
PLATES = {"hull": (HULL[0], STEEL[2], HULL[4], HULL[3], HULL[1]), "stone": (BASALT[0], BASALT[4], BASALT[3], BASALT[2], BASALT[1]),
          "brass": (COPPER[0], COPPER[4], COPPER[2], COPPER[1], COPPER[0])}
FORMS = ("machine", "port", "control", "shell", "carved", "table", "pad", "pedestal")


def guard(tier):
    return RAMPS[LOOK[min(tier, 7)][0] or "wood"]


def plate(size, material):
    """An empty face of the material with its beveled edge."""
    if material == "pearl":
        return casing(size, "front")
    c = Panel(size)
    if material == "timber":
        c.rect(0, 0, 16, 16, BARK[1])
        for row in range(4):
            y = 4 * row
            c.rect(0, y, 16, y + 3, WOOD[2 + (row % 2)])
            c.rect(0, y, 16, y + 1, WOOD[3])
            for i in range(0 if c.hd else 3):  # grain is a 16 px texture; larger tiles stay clean
                x = int(h(row, i, 1301) * 13)
                c.rect(x, y + 1 + i % 2, x + 3, y + 2 + i % 2, WOOD[1])
        for box in ((0, 0, 16, 2), (0, 14, 16, 16), (0, 0, 2, 16), (14, 0, 16, 16)):
            c.rect(*box, BARK[3])
        c.rect(0, 0, 16, 1, BARK[4])
        c.rect(0, 0, 1, 16, BARK[4])
        c.rect(0, 15, 16, 16, BARK[1])
        c.rect(15, 0, 16, 16, BARK[1])
        return c
    edge, lit, face, low, shade = PLATES[material]
    c.rect(0, 0, 16, 16, edge)
    c.rect(1, 1, 15, 15, face)
    c.rect(1, 9, 15, 15, low)
    if material == "stone":
        for i in range(0 if c.hd else 14):
            x, y = 2 + int(h(i, 0, 1303) * 11), 2 + int(h(i, 1, 1303) * 11)
            c.rect(x, y, x + 1 + i % 2, y + 1, BASALT[2 + (i % 2) * 2 - (y > 8)])
    c.rect(1, 1, 15, 2, lit)
    c.rect(1, 1, 2, 15, lit)
    c.rect(1, 14, 15, 15, shade)
    c.rect(14, 1, 15, 15, shade)
    return c


def corners(c, tier):
    """Tier-colored corner guards; blocks without a tier have none."""
    if tier is None:
        return
    ramp = guard(tier)
    for x in (0, 13):
        for y in (0, 13):
            c.rect(x, y, x + 3, y + 3, ramp[1])
            c.rect(x, y, x + 2, y + 2, ramp[3])
            c.pixel(x + 1, y + 1, ramp[4])


def pips(c, tier, ramp):
    """Eight small lamps under the window: as many lit as the tier, or a resting pair."""
    lit = 2 if tier is None else tier
    on = ramp if tier is None else guard(tier)
    for i in range(8):
        c.rect(4 + i, 12, 5 + i, 13, (on[4] if i % 2 else on[3]) if i < lit else HULL[2])


def paste(c, sign, ramp, dy=0):
    img = sign_image(sign, ramp, c.size)
    k = c.img.width // c.size
    img = img.resize((img.width * k, img.height * k), Image.NEAREST)
    c.img.alpha_composite(img, (0, max(0, round(dy * c.k))))


def front(size, material, form, sign, color, tier):
    ramp, c = RAMPS[color], plate(size, material)
    if form == "shell":
        for y in (4, 11):
            c.rect(3, y, 13, y + 1, HULL[1])
        c.rect(3, 7, 13, 9, ramp[1])
        c.rect(3, 7, 13, 8, ramp[2])
    elif form in ("carved", "table", "pedestal", "pad"):
        dark = (BARK[0],) * 5 if material == "timber" else (HULL[0],) * 5
        paste(c, sign, dark, 2)
        paste(c, sign, ramp, 1)
    else:
        if form == "port":
            c.rect(1, 1, 15, 13, ramp[1])
            c.rect(1, 1, 15, 2, ramp[3])
            c.rect(1, 1, 2, 13, ramp[3])
        window(c, 2, 3, 14, 11)
        paste(c, sign, ramp)
        pips(c, tier, ramp)
        if form == "control":
            c.rect(3, 14, 6, 15, ramp[3])
            c.rect(7, 14, 9, 15, RAMPS["amber"][3])
            c.rect(10, 14, 13, 15, RAMPS["crystal"][3])
    corners(c, tier)
    c.bloom(0.4)
    return c.image()


def side(size, material, tier):
    if material == "pearl":
        c = casing(size, "side")
    else:
        c = plate(size, material)
        if material != "timber":
            for y in (5, 8, 11):
                c.rect(4, y, 12, y + 1, HULL[1] if material != "stone" else BASALT[1])
    corners(c, tier)
    return c.image()


def top(size, material, tier):
    c = plate(size, material)
    if material in ("pearl", "hull", "brass"):
        c.rect(4, 4, 12, 12, HULL[1])
        for y in (5, 7, 9):
            c.rect(5, y, 11, y + 1, STEEL[2])
    corners(c, tier)
    return c.image()


def wool(size, ramp, seed):
    """Woven carpet: short crossed threads."""
    c = Canvas(size)
    for y in range(16):
        for x in range(16):
            v = 2 + ((x + 2 * y) % 4 == 0) - ((x + 2 * y) % 4 == 2)
            c.pixel(x, y, ramp[max(1, min(4, v + (h(x, y, seed) > 0.85)))])
    return c.image()


def cloth(size, ramp, seed):
    """A block of dyed cloth: a faint twill over one soft fold, calmer than the carpet's weave."""
    c = Canvas(size)
    for y in range(16):
        for x in range(16):
            v = (vnoise(x, y, seed, 8) - 0.5) * 0.5 + (0.14 if (x + y) % 4 < 2 else -0.14)
            near = ramp[3 if v > 0 else 1]
            c.pixel(x, y, tuple(round(a + (b - a) * min(1, abs(v))) for a, b in zip(ramp[2], near)))
    return c.image()
