"""Storage chests: textures and one shared box model, told apart by body and fittings.

Every chest is the same timber or metal box with two straps, a lid gap and a latch.
Bigger and special chests change the body material and the strap metal, so they read
apart in the world and in the inventory. Tiles are 16-native pixel art."""
from pack_palette import RAMPS, TILE, centered, h, new_tile, pick
from pack_terrain import plank_color

WOOD, STEEL, HULL = RAMPS["wood"], RAMPS["steel"], RAMPS["hull"]
LIT, DARK = (255, 240, 215), (20, 16, 34)
STRAPS = (2, 3, 12, 13)

# name: (body kind, body ramp, strap ramp, latch ramp)
CHESTS = {
    "chest": ("boards", WOOD, STEEL, RAMPS["gold"]),
    "chest_copper": ("boards", WOOD, RAMPS["copper"], RAMPS["copper"]),
    "chest_iron": ("plates", RAMPS["tin"], STEEL, RAMPS["gold"]),
    "chest_t3": ("plates", STEEL, RAMPS["gold"], RAMPS["gold"]),
    "freq_chest": ("plates", HULL, RAMPS["violet"], RAMPS["glow"]),
}
SAME_LOOK = {"chest_t1": "chest_copper", "chest_t2": "chest_iron", "ruin_sealed_chest": "chest"}


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3)) + (255,)


def rim(c, x, y, x0, y0, x1, y1):
    """Lights the upper left edge of a panel and darkens its lower right edge."""
    if not (x0 <= x < x1 and y0 <= y < y1):
        return c
    if x == x0 or y == y0:
        return mix(c, LIT, 0.22)
    if x == x1 - 1 or y == y1 - 1:
        return mix(c, DARK, 0.28)
    return c


def _body(kind, colors, x, y):
    if kind == "boards":
        return plank_color(colors, x, y, 91)
    seam = y % 8 == 7
    return pick(colors, 0.1 if seam else 0.52 + centered(h(x // 2, y, 92), 0.2))


def _panel(kind, colors, strap, lid):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            if x in STRAPS:
                c = pick(strap, 0.5 + (0.25 if x in (2, 12) else 0) + centered(h(x, y, 93), 0.2))
                if y % 6 == 3 and x in (2, 12):
                    c = strap[4]  # rivets
            else:
                c = _body(kind, colors, x, y)
            # The lid shows rows 2 to 6 of a side tile, the box rows 7 to 15.
            c = rim(c, x, y, 0, 0, 16, 16) if lid else rim(rim(c, x, y, 0, 2, 16, 7), x, y, 1, 7, 15, 16)
            img.putpixel((x, y), c)
    return img


def _latch(colors):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            c = pick(colors, 0.6 + centered(h(x, y, 94), 0.2))
            img.putpixel((x, y), colors[0] if x in (7, 8) and y == 7 else rim(c, x, y, 6, 5, 10, 9))
    return img


def _front(side, latch):
    """The side with its latch painted on, for the flat look where models are off."""
    img = side.copy()
    img.paste(latch.crop((6, 5, 10, 9)), (6, 5))
    return img


def chest_tiles():
    out = {}
    for name, (kind, colors, strap, lock) in CHESTS.items():
        side, latch = _panel(kind, colors, strap, False), _latch(lock)
        out.update({name + "_side": side, name + "_top": _panel(kind, colors, strap, True),
                    name + "_latch": latch, name + "_front": _front(side, latch)})
    return out


def chest_blocks():
    out = {}
    for name in CHESTS:
        side, top = name + "_side", name + "_top"
        out[name] = {"model": "faces", "faces": {"front": name + "_front", "side": side, "up": top, "down": top},
                     "parts": {"boxes": [
                         {"from": [1, 0, 1], "to": [15, 9, 15], "faces": {"all": side, "down": top}},
                         {"from": [1.5, 9, 1.5], "to": [14.5, 9.5, 14.5], "faces": {"all": "soot"}},
                         {"from": [0.5, 9.5, 0.5], "to": [15.5, 14, 15.5], "faces": {"all": side, "up": top, "down": top}},
                         {"from": [6.5, 7, 0], "to": [9.5, 11, 1], "faces": {"all": name + "_latch"}}]}}
    for name, source in SAME_LOOK.items():
        out[name] = dict(out[source])
    for name in out:
        if name not in ("chest", "ruin_sealed_chest"):  # the others are registered with the factory group
            out[name]["feature"] = "factory"
    return out
