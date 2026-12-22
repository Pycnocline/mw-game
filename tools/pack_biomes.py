"""Surfaces, wood, leaves and flowers of the added biomes, at any tile size.
Every pixel samples continuous noise in 16-unit design space (see `pack_terrain_hd`).
Grass tops carry their own color (no climate tint), so each biome reads apart."""
from pack_palette import RAMPS, even_wood, h, muted, pick, ramp, vnoise_f
from pack_terrain_hd import Grid

# Grass tops, darkest to lightest.
GRASS = {
    "lavender": ramp("#3c5a3a", "#527046", "#6a8a54", "#84a466", "#9ebc7a"),
    "blossom": ramp("#3e6a26", "#57862e", "#70a238", "#8cbc46", "#aad45c"),
    "redwood": ramp("#33401f", "#46552a", "#5a6c34", "#728442", "#8c9c54"),
    "rain": ramp("#14502a", "#1c6a32", "#27843a", "#38a044", "#56bc54"),
    "grove": ramp("#4a6a2e", "#628438", "#7c9e44", "#98b854", "#b6d06a"),
    "birch": ramp("#3a6a40", "#4e864e", "#66a25e", "#82bc72", "#a2d48a"),
    "golden": ramp("#646030", "#807c3c", "#9c984c", "#b8b460", "#d2ce7c"),
}
GRASS = {name: muted(colors) for name, colors in GRASS.items()}
# Fallen leaves and petals scattered on some tops: color list and density.
LITTER = {
    "lavender": (RAMPS["violet"][3:], 0.03),
    "redwood": ([(138, 74, 46, 255), (110, 56, 36, 255)], 0.14),
    "golden": ([(214, 130, 38, 255), (232, 184, 56, 255), (168, 82, 34, 255)], 0.05),
    "blossom": ([(240, 240, 224, 255), (244, 208, 72, 255)], 0.02),
}
LEAVES = {
    "redwood": (ramp("#122a1e", "#1c3e2a", "#285236", "#376844", "#4c8256"), 0.16),
    "violet": (ramp("#3a2260", "#553288", "#7448ac", "#9668c8", "#bc92e0"), 0.20),
    "golden": (ramp("#7a3a14", "#a8561a", "#d07c22", "#e8a634", "#f6cc58"), 0.22),
    "rain": (muted(ramp("#0c3a20", "#12542a", "#1c7034", "#2c8c3e", "#48a84c")), 0.14),
}
REDWOOD = ramp("#2e1410", "#4a1e16", "#6a2c1e", "#8a3e28", "#a85636")


def _surface(size, name, seed):
    """Top face and side face: grass over soil with an uneven fringe."""
    top, side = Grid(size, seed), Grid(size, seed + 1)
    colors = GRASS[name]
    litter, chance = LITTER.get(name, ((), 0))
    for x, y, xd, yd in top.each():
        v = (top.fbm(x, y, xd, yd) - 0.5) * 1.1 + 0.5
        top.img.putpixel((x, y), pick(colors, v))
        if litter and top.cell(xd, yd, 2, seed + 2) > 1 - chance:
            top.img.putpixel((x, y), litter[int(top.cell(xd, yd, 2, seed + 3) * len(litter))])
    for x, y, xd, yd in side.each():
        fringe = 3 + h(int(xd), 0, seed + 4) * 3
        if yd < fringe:
            side.img.putpixel((x, y), pick(colors, side.fbm(x, y, xd, yd) - 0.05))
        else:
            side.img.putpixel((x, y), pick(RAMPS["soil"], side.fbm(x, y, xd, yd, seed + 5)))
    return top.img, side.img


def _leaves(size, colors, gap, seed):
    g = Grid(size, seed)
    for x, y, xd, yd in g.each():
        if g.cell(xd, yd, 2, 0) <= gap:
            continue
        g.img.putpixel((x, y), pick(colors, g.fbm(x, y, xd, yd, seed + 1)))
    return g.img


def _redwood_log(size):
    side, top = Grid(size, 741), Grid(size, 742)
    bark = even_wood(REDWOOD)
    for x, y, xd, yd in side.each():
        ridge = (xd + vnoise_f(xd, yd, 743, 5) * 2) % 4
        v = (0.15 if ridge < 1 else 0.55 if ridge < 2.5 else 0.75) + h(int(xd), int(yd // 3), 744) * 0.2
        side.img.putpixel((x, y), pick(bark, v))
    for x, y, xd, yd in top.each():
        d = max(abs(xd - 8), abs(yd - 8))
        ring = 0.55 if int(d) % 3 else 0.25
        top.img.putpixel((x, y), pick(bark if d > 6 else RAMPS["wood"], ring + h(x, y, 745) * 0.2))
    return side.img, top.img


def biome_tiles(size):
    out = {}
    for i, name in enumerate(GRASS):
        out[f"biome_surface_{name}"], out[f"biome_surface_{name}_side"] = _surface(size, name, 701 + i * 6)
    for i, (name, (colors, gap)) in enumerate(LEAVES.items()):
        out[f"leaves_{name}"] = _leaves(size, colors, gap, 751 + i * 3)
    out["log_redwood_side"], out["log_redwood_top"] = _redwood_log(size)
    return out


def biome_blocks():
    """Manifest entries for blocks.json."""
    b = {f"biome_surface_{n}": {"model": "faces", "faces": {
        "up": f"biome_surface_{n}", "side": f"biome_surface_{n}_side", "down": "dirt"}} for n in GRASS}
    for n in LEAVES:
        b[f"leaves_{n}"] = {"model": "faces", "render": "cutout", "faces": {"all": f"leaves_{n}"}}
    b["log_redwood"] = {"model": "faces", "faces": {
        "up": "log_redwood_top", "down": "log_redwood_top", "side": "log_redwood_side"}}
    return b
