"""Survival, first-tier and survey item icons drawn natively at any tile size.

Same rules as `pack_icon_kit`: flat front view, light from the top left, the
darkest tone only on the lower and right edge, no black outline, one silhouette
per kind. Pieces that carry a function color (screen, buckle, indicator) use
the function palette from the style guide."""
import math

from PIL import Image

from pack_canvas import Canvas
from pack_palette import RAMPS

WOOD, BARK, STEEL, AMBER, TEAL = (RAMPS[k] for k in ("wood", "bark", "steel", "amber", "teal"))
HULL, PEARL, VIOLET, SAND, VINE = (RAMPS[k] for k in ("hull", "pearl", "violet", "sand", "vine"))


def _disc(cx, cy, r, n=24):
    return [(cx + r * math.cos(2 * math.pi * i / n), cy + r * math.sin(2 * math.pi * i / n)) for i in range(n)]


def _band(c, p0, p1, width, light, mid, dark):
    """A straight strip from p0 to p1: lit upper edge, mid body, shaded lower edge."""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    ln = math.hypot(dx, dy)
    nx, ny = -dy / ln * width / 2, dx / ln * width / 2
    for off, col in ((1.0, dark), (0.35, mid), (-0.3, light)):
        k = off
        c.poly([(p0[0] - nx * (1 if k >= 0 else 1), p0[1] - ny), (p1[0] - nx, p1[1] - ny),
                (p1[0] + nx * k, p1[1] + ny * k), (p0[0] + nx * k, p0[1] + ny * k)], col)


def fiber(size):
    c = Canvas(size)
    for i, x in enumerate((4.5, 6.5, 8.5, 10.5, 12)):
        col = SAND[3] if i % 2 else SAND[2]
        c.line((x - 1.2, 13.5 - (i % 2)), (x + 0.6, 2.5 + (i % 3)), 1.3, col)
        c.line((x - 1.5, 13.2), (x + 0.2, 2.8), 0.35, SAND[4])
    c.poly([(2.5, 6.5), (13.5, 6.5), (13.5, 9.2), (2.5, 9.2)], VINE[2])
    c.rect(2.5, 6.5, 13.5, 7.2, VINE[3])
    c.rect(2.5, 8.6, 13.5, 9.2, VINE[0])
    return c.image()


def strap(size):
    c = Canvas(size)
    _band(c, (2.5, 13), (13.5, 3), 3.0, BARK[4], BARK[3], BARK[1])
    c.line((3.5, 12.4), (12.5, 4.2), 0.4, WOOD[4])
    c.poly([(6.2, 8.2), (9.2, 5.6), (10.4, 7.0), (7.4, 9.6)], STEEL[3])
    c.poly([(7.1, 8.1), (9.1, 6.3), (9.7, 7.0), (7.7, 8.8)], HULL[1])
    c.line((6.4, 8.0), (9.2, 5.6), 0.5, STEEL[4])
    return c.image()


def bulk_core(size):
    c = Canvas(size)
    for p in ((8, 0.8), (8, 15.2), (0.8, 8), (15.2, 8)):
        c.line((8, 8), p, 1.2, STEEL[3])
    c.poly([(8, 2), (14, 8), (8, 14), (2, 8)], TEAL[1])
    c.poly([(8, 2), (2, 8), (8, 8)], TEAL[4])
    c.poly([(8, 2), (14, 8), (8, 8)], TEAL[3])
    c.poly([(2, 8), (8, 14), (8, 8)], TEAL[2])
    c.poly([(14, 8), (8, 14), (8, 8)], TEAL[1])
    c.poly([(8, 5), (11, 8), (8, 11), (5, 8)], TEAL[3])
    c.poly([(8, 5.8), (6, 8), (8, 8)], RAMPS["glow"][4])
    return c.image()


def pouch(size):
    c = Canvas(size)
    t = RAMPS["tin"]
    c.poly(_disc(8, 10, 4.9), t[2])
    c.poly([(x - 0.7, y - 0.5) for x, y in _disc(8, 10, 3.8)], t[3])
    c.poly([(6, 5.4), (10, 5.4), (11, 7), (5, 7)], t[2])
    c.rect(6, 4.5, 10, 5.6, t[3])
    c.rect(5, 6.6, 11, 7.2, t[0])
    c.line((6.2, 4.6), (4.6, 2.6), 0.7, AMBER[2])
    c.line((9.8, 4.6), (11.4, 2.6), 0.7, AMBER[3])
    c.rect(7.6, 4.2, 8.4, 6, AMBER[4])
    return c.image()


def _pack(c, body, edge, flap):
    c.poly([(3.5, 4.5), (12.5, 4.5), (13, 13.5), (3, 13.5)], edge)
    c.poly([(4, 4.8), (12, 4.8), (12.4, 13), (3.6, 13)], body[2])
    c.poly([(4, 4.8), (7.5, 4.8), (7.2, 13), (3.6, 13)], body[3])
    c.rect(3.6, 12.2, 12.4, 13, body[1])
    c.poly([(4, 4.8), (12, 4.8), (11.4, 8.4), (4.6, 8.4)], flap[2])
    c.poly([(4, 4.8), (8, 4.8), (7.8, 8.4), (4.6, 8.4)], flap[3])
    c.rect(4.6, 8.0, 11.4, 8.6, flap[0])
    c.poly([(7, 7.6), (9, 7.6), (9, 9.4), (7, 9.4)], STEEL[3])
    c.rect(7, 7.6, 9, 8.1, STEEL[4])
    for x in (2.2, 13.2):
        c.poly([(x, 7), (x + 1.1, 7), (x + 1.1, 12.5), (x, 12.5)], edge)
    return c


def leather_pack(size):
    return _pack(Canvas(size), RAMPS["copper"], BARK[0], BARK).image()


def frame_pack(size):
    c = Canvas(size)
    _pack(c, STEEL, STEEL[0], STEEL)
    c.rect(1.6, 2.6, 2.6, 14, STEEL[4])
    c.rect(13.4, 2.6, 14.4, 14, STEEL[2])
    c.rect(1.6, 2.2, 14.4, 3.2, STEEL[4])
    c.rect(1.6, 14, 14.4, 14.8, STEEL[1])
    c.rect(6.6, 10.4, 9.4, 11.2, AMBER[3])
    return c.image()


def labeler(size):
    c = Canvas(size)
    c.poly([(2.5, 3.5), (12.5, 3.5), (12.5, 11.5), (2.5, 11.5)], HULL[0])
    c.poly([(3, 4), (12, 4), (12, 11), (3, 11)], PEARL[2])
    c.poly([(3, 4), (12, 4), (12, 6), (3, 6)], PEARL[4])
    c.rect(3, 4, 3.7, 11, PEARL[4])
    c.rect(4.6, 6.4, 10.4, 9, HULL[0])
    c.rect(5, 6.8, 10, 8.6, VIOLET[2])
    c.rect(5, 6.8, 10, 7.4, VIOLET[3])
    c.rect(5.6, 7.6, 6.6, 8, VIOLET[4])
    for x in (4.6, 7, 9.4):
        c.rect(x, 9.6, x + 1.4, 10.4, HULL[3])
    c.poly([(9, 11.5), (13, 11.5), (13, 15), (12, 14.2), (11, 15), (10, 14.2), (9, 15)], PEARL[4])
    c.rect(9.6, 12.4, 12.4, 12.8, VIOLET[3])
    return c.image()


def flow_tool(size):
    c = Canvas(size)
    _band(c, (3, 13.5), (10.5, 6), 2.6, PEARL[4], PEARL[3], HULL[1])
    c.poly(_disc(11.6, 4.6, 3.2), PEARL[3])
    c.poly([(x - 0.4, y - 0.4) for x, y in _disc(11.6, 4.6, 2.6)], PEARL[4])
    c.poly([(11.5, 4.6), (15, 2.4), (15, 6.8)], (0, 0, 0, 0))
    c.line((11.6, 4.6), (14.4, 2.6), 0.6, HULL[0])
    c.poly([(3, 12.5), (5.2, 12.5), (5.2, 11.6), (6.8, 13), (5.2, 14.4), (5.2, 13.5), (3, 13.5)], AMBER[3])
    return c.image()


def wooden_door(size):
    c = Canvas(size)
    c.rect(3, 1, 13, 15, BARK[0])
    c.rect(3.5, 1.5, 12.5, 14.5, WOOD[2])
    c.rect(3.5, 1.5, 4.4, 14.5, WOOD[4])
    c.rect(12.0, 1.5, 12.5, 14.5, WOOD[1])
    for y0 in (3, 8.4):
        c.rect(5.4, y0, 10.6, y0 + 4.2, WOOD[0])
        c.rect(5.7, y0 + 0.3, 10.6, y0 + 4.2, WOOD[3])
        c.rect(5.7, y0 + 0.3, 10.3, y0 + 0.8, WOOD[4])
    for y in (4, 11):
        c.rect(3.5, y, 4.6, y + 1, HULL[2])
    c.poly(_disc(10.6, 8.0, 0.8), HULL[0])
    c.poly(_disc(10.4, 7.8, 0.5), STEEL[3])
    return c.image()


def bed(size):
    c = Canvas(size)
    cu, sn = RAMPS["copper"], RAMPS["snow"]
    c.rect(1, 5, 2.6, 14, BARK[1])
    c.rect(1, 5, 1.6, 14, WOOD[3])
    c.rect(1, 11, 15, 12.6, WOOD[1])
    c.rect(1, 12.2, 15, 12.8, BARK[0])
    for x in (2, 13.4):
        c.rect(x, 12.6, x + 1, 14.6, BARK[0])
    c.poly([(2.6, 8), (6.4, 8), (6.8, 11), (2.6, 11)], sn[2])
    c.rect(2.6, 8, 6.4, 8.8, sn[4])
    c.poly([(6.4, 8.4), (15, 8.4), (15, 11), (6.6, 11)], cu[2])
    c.rect(6.4, 8.4, 15, 9.2, cu[3])
    c.rect(6.6, 10.4, 15, 11, cu[0])
    if c.hd:
        for x in range(8, 15, 2):
            c.line((x, 9.4), (x - 0.8, 10.2), 0.3, cu[1])
    return c.image()


def charcoal(size):
    from pack_icon_kit import lump
    return lump(size, "coal")


def survey(size, fluid, colors):
    """A hull disc with a drop (or three wisps for gas) in the fluid color."""
    dark, mid, light = colors
    c = Canvas(size)
    c.poly(_disc(8, 8, 7), HULL[0])
    c.poly(_disc(8, 8, 6.2), HULL[1])
    c.poly([(x - 0.3, y - 0.3) for x, y in _disc(8, 8, 5.6)], HULL[2])
    if fluid == "light_gas":
        for y, x0, x1 in ((5.2, 5, 9.2), (8.2, 7, 12), (11.2, 5, 10)):
            c.rect(x0, y, x1, y + 1.0, light)
            c.rect(x0, y + 1.0, x1, y + 1.7, mid)
        return c.image()
    drop = [(8, 2.4), (10.4, 6), (11.6, 8.8), (10.6, 11.4), (8, 12.6), (5.4, 11.4), (4.4, 8.8), (5.6, 6)]
    c.poly(drop, mid)
    c.poly([(8, 2.4), (5.6, 6), (4.4, 8.8), (5.4, 11.4), (6.4, 11), (6.2, 8), (7.2, 5.4)], light)
    c.poly([(10.4, 6), (11.6, 8.8), (10.6, 11.4), (8, 12.6), (8.6, 11.6), (10.2, 9)], dark)
    if fluid == "crude_oil":
        c.rect(5, 13.2, 11, 14, AMBER[3])
    return c.image()


def conduit_segment(size, arm):
    """A conduit item icon: the arm texture turned 45 degrees, centered in the tile."""
    turned = arm.rotate(45, resample=Image.BICUBIC, expand=True)
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    turned = turned.resize((round(turned.width * 0.94), round(turned.height * 0.94)), Image.LANCZOS)
    out.alpha_composite(turned, ((size - turned.width) // 2, (size - turned.height) // 2))
    return out


def native_icons(size, fluid_colors):
    icons = {
        "fiber": fiber(size), "strap": strap(size), "bulk_core": bulk_core(size), "pouch": pouch(size),
        "leather_pack": leather_pack(size), "frame_pack": frame_pack(size), "labeler": labeler(size),
        "flow_tool": flow_tool(size), "wooden_door": wooden_door(size), "bed": bed(size),
    }
    icons.update({"survey_" + f: survey(size, f, col) for f, col in fluid_colors.items()})
    return icons


def conduit_icons(tiles):
    """Item icons of the cables and pipes of every tier, from the tier's own arm texture."""
    out = {"fluid_pipe": conduit_segment(tiles["fluid_pipe_t0_arm"].width, tiles["fluid_pipe_t0_arm"]),
           "cable": conduit_segment(tiles["cable_t0_arm"].width, tiles["cable_t0_arm"]),
           "pipe": conduit_segment(tiles["pipe_t0_arm"].width, tiles["pipe_t0_arm"])}
    for n in range(1, 8):
        for kind in ("pipe", "fluid_pipe"):
            arm = tiles[f"{kind}_t{n}_arm"]
            out[f"{kind}_t{n}"] = conduit_segment(arm.width, arm)
    return out
