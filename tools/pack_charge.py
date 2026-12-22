"""The blasting charge: a slate case with an amber chevron belt and a coiled fuse on top.

The lit block is the same case with the belt glowing and the coil burning."""
from pack_palette import RAMPS, TILE, centered, h, new_tile, pick

CASE, AMBER, CORD = RAMPS["slate"], RAMPS["amber"], RAMPS["sand"]
LIT_GLOW = {"level": 11, "color": "#ff9c48"}


def _tile(color):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), color(x, y))
    return img


def _case(x, y):
    """Dark plating: lit top-left rim, shaded bottom-right rim, a rivet in each corner."""
    if x in (2, 13) and y in (2, 13):
        return pick(CASE, 0.95)
    edge = 0.25 if x == 0 or y == 0 else -0.25 if x == 15 or y == 15 else 0
    return pick(CASE, 0.38 + edge + centered(h(x, y, 611), 0.12))


def _side(lit):
    def color(x, y):
        if y in (4, 11):
            return pick(CASE, 0.05)
        if not 4 < y < 11:
            return _case(x, y)
        # Chevrons point up, two to a face, and join up with the next block.
        bright = (y + abs(x % 8 - 4)) % 6 < 3
        level = (0.92 if bright else 0.5) if lit else (0.68 if bright else 0.0)
        return pick(AMBER, level + centered(h(x, y, 612), 0.1)) if bright or lit else pick(CASE, 0.08)
    return color


def _top(lit):
    def color(x, y):
        dx, dy = abs(x - 7.5), abs(y - 7.5)
        ring = max(dx, dy) if min(dx, dy) < 3 else (dx + dy) - 2.5
        if ring < 1:
            return pick(AMBER, 1.0 if lit else 0.35)
        if ring < 5.5:
            coil = int(ring) % 2
            if lit and coil:
                return pick(AMBER, 0.75 + centered(h(x, y, 613), 0.3))
            return pick(CORD, 0.55 + centered(h(x, y, 614), 0.3)) if coil else pick(CASE, 0.0)
        return _case(x, y)
    return color


def charge_tiles():
    return {f"charge{end}_{face}": _tile(paint(lit)) for end, lit in (("", False), ("_lit", True))
            for face, paint in (("side", _side), ("top", _top))}


def charge_blocks():
    def entry(end, **more):
        cap = f"charge{end}_top"
        return {"model": "faces", "faces": {"up": cap, "down": cap, "side": f"charge{end}_side"}, **more}
    return {"charge": entry(""), "charge_lit": entry("_lit", light=dict(LIT_GLOW))}
