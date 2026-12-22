"""Surface maps of the machine family, drawn from the same looks and boxes as the art in
`pack_tech_looks`: the window is sunk glass, its sign and the lit pips glow, guards and
plates are metal, timber and stone shells are not. Always 16 px; larger packs enlarge it."""
from PIL import Image, ImageDraw

from pack_glyphs import sign_image
from pack_palette import RAMPS

# material -> plate surface. Painted hull is dark, so it is a coated surface, not bare metal.
PLATES = {"pearl": (176, 255, 0, 255), "hull": (132, 0, 0, 255), "brass": (190, 255, 0, 255), "timber": (72, 0, 0, 255), "stone": (56, 0, 0, 255)}
GUARD, WOOD_GUARD = (200, 255, 0, 255), (72, 0, 0, 255)
GLASS, LIGHT, SLOT, DEEP = (230, 0, 0, 223), (230, 0, 255, 223), (90, 0, 0, 223), (60, 0, 0, 207)
CARVED_LIGHT = (120, 0, 200, 215)


def _box(draw, x0, y0, x1, y1, value):
    draw.rectangle([x0, y0, x1 - 1, y1 - 1], fill=value)


def _plate(material):
    img = Image.new("RGBA", (16, 16), PLATES[material])
    draw = ImageDraw.Draw(img)
    if material == "timber":  # joints between the boards, inside the frame
        for y in (3, 7, 11):
            _box(draw, 2, y, 14, y + 1, (32, 0, 0, 215))
    return img, draw


def _corners(draw, tier):
    if tier is not None:
        for x in (0, 13):
            for y in (0, 13):
                _box(draw, x, y, x + 3, y + 3, GUARD if tier else WOOD_GUARD)


def _sign(img, name, value, dy=0):
    mask = sign_image(name, RAMPS["glow"], 16).getchannel("A").point(lambda v: 255 if v > 127 else 0)
    img.paste(value, (0, dy), mask)


def front_surface(material, form, sign, color, tier):
    img, draw = _plate(material)
    if form == "shell":
        for y in (4, 11):
            _box(draw, 3, y, 13, y + 1, SLOT)
        _box(draw, 3, 7, 13, 9, (170, 0, 0, 255))  # painted stripe
    elif form in ("carved", "table", "pedestal", "pad"):
        _sign(img, sign, DEEP, 2)
        _sign(img, sign, CARVED_LIGHT, 1)
    else:
        if form == "port":
            _box(draw, 1, 1, 15, 13, (170, 0, 0, 255))
        _box(draw, 2, 3, 14, 11, GLASS)
        _sign(img, sign, LIGHT)
        for i in range(8):
            _box(draw, 4 + i, 12, 5 + i, 13, LIGHT if i < (2 if tier is None else tier) else SLOT)
        if form == "control":
            for x0, x1 in ((3, 6), (7, 9), (10, 13)):
                _box(draw, x0, 14, x1, 15, (200, 0, 150, 255))
    _corners(draw, tier)
    return img


def side_surface(material, tier):
    img, draw = _plate(material)
    if material != "timber":
        for y in (5, 8, 11):
            _box(draw, 4, y, 12, y + 1, SLOT)
    _corners(draw, tier)
    return img


def top_surface(material, tier):
    img, draw = _plate(material)
    if material in ("pearl", "hull", "brass"):
        _box(draw, 4, 4, 12, 12, DEEP)
        for y in (5, 7, 9):
            _box(draw, 5, y, 11, y + 1, (170, 255, 0, 239))
    _corners(draw, tier)
    return img


def tech_surface(look, part):
    """`look` as in `pack_tech_blocks`; `part` is "front", "side" or "top"."""
    if part == "front":
        return front_surface(*look)
    return (side_surface if part == "side" else top_surface)(look[0], look[4])
