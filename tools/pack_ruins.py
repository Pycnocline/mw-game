"""Deep-ruin blocks: weathered violet-gray brick, cracked brick, floor tiles, a fluted
pillar, three sealed doors (rune color = required cutting tier), the tower-base marker
and the descending stair. Deterministic pixel art on the 16 px tile; names match
`docs/design/world/content.md`."""
from pack_palette import RAMPS, TILE, fbm, h, new_tile, noise_tile, pick, ramp

STONE = ramp("#2d2b31", "#413f47", "#58555d", "#716e77", "#8c8991")
MORTAR = STONE[0]
HULL_DARK = ramp("#14141e")[0]
RUNES = {1: RAMPS["glow"], 2: RAMPS["amber"], 3: RAMPS["violet"]}  # door tier -> rune color


def _moss(img, seed, chance):
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, seed) > 1 - chance and y % 4 != 3:
                img.putpixel((x, y), RAMPS["leaf"][1 + int(h(y, x, seed + 1) * 2)])


def brick(seed=701, cracked=False):
    img = new_tile()
    for y in range(TILE):
        row = y // 4
        for x in range(TILE):
            xx = (x + (4 if row % 2 else 0)) % 8
            if y % 4 == 3 or xx == 7:
                img.putpixel((x, y), MORTAR)
            else:
                img.putpixel((x, y), pick(STONE, fbm(x, y, seed) * 0.8 + (0.12 if y % 4 == 0 else 0)))
    if cracked:
        for i in range(14):  # a jagged crack from top-left to bottom-right
            x, y = 2 + i, 1 + i + (1 if i % 3 == 0 else 0)
            if 0 <= x < TILE and 0 <= y < TILE:
                img.putpixel((x, y), HULL_DARK)
                if i % 2 == 0 and x + 1 < TILE:
                    img.putpixel((x + 1, y), STONE[1])
        for x, y in ((10, 3), (11, 3), (4, 9), (5, 10)):  # chipped corners
            img.putpixel((x, y), MORTAR)
    _moss(img, seed + 9, 0.05)
    return img


def floor():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            if x % 8 == 7 or y % 8 == 7:
                img.putpixel((x, y), MORTAR)
            else:
                worn = 0.25 if 2 <= x % 8 <= 5 and 2 <= y % 8 <= 5 else 0
                img.putpixel((x, y), pick(STONE, fbm(x, y, 711) * 0.7 + worn))
    _moss(img, 712, 0.04)
    return img


def pillar():
    side, top = new_tile(), new_tile()
    for y in range(TILE):
        for x in range(TILE):
            flute = (x % 4) in (1, 2)
            side.putpixel((x, y), pick(STONE, 0.55 if flute else 0.3 + h(x, y, 721) * 0.2))
            if y < 2 or y > 13:
                side.putpixel((x, y), STONE[4] if y < 2 else STONE[1])  # capital and base
            d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
            top.putpixel((x, y), STONE[0] if d > 7.2 else STONE[3] if d > 5 else pick(STONE, 0.5 + h(x, y, 722) * 0.2))
    return side, top


def door(tier):
    """A sealed slab: dark frame, a glowing rune ring whose color is the tier."""
    r = RUNES[tier]
    img = noise_tile(STONE, 730 + tier, contrast=0.7)
    for i in range(TILE):
        for k in (0, 1):
            for p in ((i, k), (i, 15 - k), (k, i), (15 - k, i)):
                img.putpixel(p, MORTAR)
    for y in range(TILE):
        for x in range(TILE):
            d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
            if 4.2 < d < 5.4:
                img.putpixel((x, y), r[3])
    for k in range(tier):  # one pip per tier in the middle
        img.putpixel((6 + k * 2 - (tier - 1), 7), r[4])
        img.putpixel((6 + k * 2 - (tier - 1), 8), r[4])
    return img


def marker():
    """A broken tower base seen from the side: stacked blocks with a gap."""
    img = brick(741)
    for y in range(0, 5):
        for x in range(TILE):
            if (x * 7 + y * 3) % 11 < 4 + y:
                img.putpixel((x, y), (0, 0, 0, 0) if y < 2 else MORTAR)
    return img


def stair():
    side = new_tile()
    for y in range(TILE):
        step = y // 4
        for x in range(TILE):
            edge = y % 4 == 3
            side.putpixel((x, y), MORTAR if edge else pick(STONE, 0.35 + step * 0.12 + h(x, y, 751) * 0.2))
    return side


def ruin_tiles():
    side, top = pillar()
    tiles = {"ruin_brick": brick(), "ruin_brick_cracked": brick(702, True), "ruin_floor": floor(),
             "ruin_pillar_side": side, "ruin_pillar_top": top, "ruin_marker": marker(), "ruin_stair": stair()}
    tiles.update({f"ruin_door_t{t}": door(t) for t in (1, 2, 3)})
    return tiles


def ruin_blocks():
    cube = lambda tex: {"model": "faces", "faces": {"all": tex}}  # noqa: E731
    b = {n: cube(n) for n in ("ruin_brick", "ruin_brick_cracked", "ruin_floor")}
    b["ruin_pillar"] = {"model": "faces", "faces": {"side": "ruin_pillar_side", "up": "ruin_pillar_top", "down": "ruin_pillar_top"}}
    b["ruin_sealed_archive"] = {"model": "faces", "faces": {"side": "cabinet_front", "up": "ruin_pillar_top", "down": "ruin_pillar_top"}}
    b["ruin_marker"] = {"model": "faces", "render": "cutout", "faces": {"all": "ruin_marker"}}
    b["ruin_stair"] = {"model": "faces", "faces": {"up": "ruin_floor", "down": "ruin_floor", "side": "ruin_stair"}}
    for t in (1, 2, 3):
        b[f"ruin_door_t{t}"] = {**cube(f"ruin_door_t{t}"), "emission": 0.35, "light": {"level": 8 + t, "color": "#" + "".join(f"{c:02x}" for c in RUNES[t][3][:3])}}
    return b
