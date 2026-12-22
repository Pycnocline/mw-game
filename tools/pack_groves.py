"""Trees, soils, ores and dyed blocks of the wider content shards.

Trees reuse the bark, sawn end and leaf patterns of `pack_terrain` with their own
colors. Fruit trees carry their fruit in the foliage. Tiles are 16-native."""
import pack_masonry as m
from pack_palette import RAMPS, TILE, h, pick, ramp
from pack_terrain import bark, cut_end, leaf_tile, stone

# name: (leaf ramp, fruit colors, bark ramp)
TREES = {
    "citrus": (ramp("#1f4a22", "#2d6a2a", "#3f8834", "#5ba844", "#84c860"), ("#f29a2e", "#ffc24a"),
               ramp("#3a3026", "#54463a", "#6e5e4c", "#8a7860", "#a8967a")),
    "fruit": (ramp("#24441e", "#346228", "#488034", "#649e44", "#8cbe5e"), ("#c8342e", "#ee6a50"),
              ramp("#33241c", "#4c362a", "#664b3a", "#82634c", "#a07e62")),
    "nut": (ramp("#3a4a1c", "#526624", "#6c822e", "#8a9e3e", "#aebc5a"), ("#7a4a26", "#a06a3a"),
            ramp("#2c2824", "#443e38", "#5c544c", "#766c62", "#928678")),
    "maple": (ramp("#6a1a16", "#96281c", "#c03e22", "#e0602e", "#f68e4a"), (),
              ramp("#38302e", "#524844", "#6c605a", "#887a72", "#a6968c")),
    "palm": (ramp("#1c5236", "#287246", "#389256", "#56b06a", "#86cc88"), ("#6a4426", "#8c6038"),
             ramp("#5a4630", "#7a6242", "#9a7e56", "#b89a6c", "#d4b888")),
    "frost": (ramp("#5a86a8", "#7ca6c4", "#a0c4dc", "#c4dff0", "#ebf8ff"), (),
              ramp("#4a5464", "#64707f", "#808d9b", "#9eaab6", "#c0cad2")),
    "resin": (ramp("#223c2a", "#305434", "#426e40", "#5c8a50", "#80a868"), ("#e08a2e", "#f8b850"),
              ramp("#3c2016", "#58301e", "#764228", "#945836", "#b4724a")),
    "giant": (ramp("#123a26", "#1a5232", "#266c3e", "#38884e", "#58a868"), (),
              ramp("#2a1c18", "#3e2a22", "#543a2e", "#6e4e3c", "#8a6650")),
}
DYES = {
    "red": "#b8302e", "orange": "#dd7324", "yellow": "#e8c034", "lime": "#8cc43a", "green": "#3f8a3c", "teal": "#2a8f80",
    "cyan": "#38b0c4", "azure": "#4a8fe0", "blue": "#3a52b8", "violet": "#7046c0", "magenta": "#b844b4", "rose": "#e0708e",
}
PEAT = ramp("#17120f", "#241b16", "#33271e", "#443428", "#5a4636")
HUMUS = ramp("#1f1712", "#30231a", "#443222", "#5a442e", "#765c40")
STRAW = ramp("#8a6a24", "#b08c32", "#d0ae48", "#e6ca66", "#f6e494")
# name: (vein ramp, seed)
ORES = {"bauxite": (RAMPS["copper"], 721), "chromium": (RAMPS["zinc"], 723), "clay": (ramp("#6a5a64", "#8a7884", "#a896a2", "#c4b4be", "#ded2d8"), 725),
        "tungsten": (RAMPS["lead"], 729),
        "uranium": (ramp("#2a5a1c", "#418a24", "#62b832", "#92e052", "#ccff94"), 727)}
OUTCROPS = {"titanium": (RAMPS["tin"], 731), "tungsten": (RAMPS["lead"], 733), "iridium": (RAMPS["quartz"], 735),
            "reef_crystal": (RAMPS["frost"], 737), "reef_slag": (RAMPS["amber"], 739)}


def shades(color):
    """A five step ramp around one color: shadows turn cool, highlights warm."""
    base = tuple(int(color[i:i + 2], 16) for i in (1, 3, 5))
    return [m.mix(base, m.DARK, 0.5), m.mix(base, m.DARK, 0.25), base + (255,), m.mix(base, m.LIGHT, 0.22), m.mix(base, m.LIGHT, 0.45)]


def _fruited(leaves, colors, seed):
    if colors:
        dark, light = ramp(*colors)
        for i in range(5):
            x, y = int(h(i, 0, seed) * 14), int(h(i, 1, seed) * 14)
            for dx, dy, c in ((0, 0, light), (1, 0, dark), (0, 1, dark), (1, 1, dark)):
                leaves.putpixel((x + dx, y + dy), c)
    return leaves


def nuggets(base, colors, seed, count=6):
    """Clusters of three to four pixels set into `base`, lit from the top left."""
    img = base.copy()
    for i in range(count):
        x, y = int((i % 3 + h(i, 0, seed) * 0.7) * 5.3), int((i // 3 + h(i, 1, seed) * 0.7) * 8)
        for dx, dy, shade in ((0, 0, 4), (1, 0, 3), (0, 1, 2), (1, 1, 1), (2, 1, 2), (1, 2, 0)):
            if shade != 2 or h(i, dx, seed + 1) > 0.3:
                img.putpixel(((x + dx) % TILE, (y + dy) % TILE), colors[shade])
    return img


def _wool(r, seed):
    """Pressed pigment: a soft woven surface."""
    return m.tile(lambda x, y: pick(r, m.grain(x, y, seed, 0.52 + (0.1 if (x + y) % 4 < 2 else -0.06), 0.2, 0.16)))


def _farmland(r, seed):
    """Ploughed rows seen from above."""
    row = (0.25, 0.5, 0.72, 0.5)
    return m.tile(lambda x, y: pick(r, row[y % 4] + (m.grain(x, y, seed, 0, 0.2, 0.25))))


def _hay():
    side = m.tile(lambda x, y: RAMPS["crystal"][1 + (x % 3 == 0)] if y in (4, 11)
                  else pick(STRAW, 0.5 + (h(x, y // 5, 741) - 0.5) * 0.7 + (h(x, y, 742) - 0.5) * 0.2))
    return side, m.tile(lambda x, y: pick(STRAW, 0.3 + (int(max(abs(x - 7.5), abs(y - 7.5))) % 3) * 0.22 + h(x, y, 743) * 0.15))


def _stripes():
    return m.tile(lambda x, y: m.rim(pick(RAMPS["gold"] if (x + y) % 8 < 4 else RAMPS["coal"], 0.55 + (h(x, y, 745) - 0.5) * 0.2),
                                     x, y, 0, 0, 16, 16))


def grove_tiles():
    t = {}
    for i, (name, (leaf, fruit, rind)) in enumerate(TREES.items()):
        t["leaves_" + name] = _fruited(leaf_tile(leaf, 701 + i * 11), fruit, 705 + i * 11)
        t[f"log_{name}_side"] = bark(rind, 801 + i * 11)
        t[f"log_{name}_top"] = cut_end(rind, RAMPS["wood"], 805 + i * 11)
    for i, (name, color) in enumerate(DYES.items()):
        t["dye_" + name] = _wool(shades(color), 901 + i * 3)
    for prefix, table in (("ore_", ORES), ("outcrop_", OUTCROPS)):
        for name, (colors, seed) in table.items():
            t[prefix + name] = nuggets(stone(), colors, seed, 6 if prefix == "ore_" else 9)
    t["soil_bog"] = m.tile(lambda x, y: pick(PEAT, m.grain(x, y, 751, 0.45, 0.6, 0.3)))
    t["soil_humus"] = m.tile(lambda x, y: pick(HUMUS, m.grain(x, y, 753, 0.5, 0.6, 0.35)))
    t["farmland_top"], t["farmland_rich_top"] = _farmland(RAMPS["soil"], 755), _farmland(HUMUS, 757)
    t["hay_bale_side"], t["hay_bale_top"] = _hay()
    t["stripe_floor"] = _stripes()
    return t


def grove_blocks():
    b = {}
    for name in TREES:
        b["leaves_" + name] = {"model": "faces", "render": "cutout", "faces": {"all": "leaves_" + name}}
        end = f"log_{name}_top"
        b["log_" + name] = {"model": "faces", "faces": {"side": f"log_{name}_side", "up": end, "down": end}}
    plain = ["dye_" + n for n in DYES] + ["ore_" + n for n in ORES] + ["outcrop_" + n for n in OUTCROPS]
    for name in [*plain, "soil_bog", "soil_humus", "stripe_floor"]:
        b[name] = {"model": "faces", "faces": {"all": name}}
    for name, side in (("farmland", "dirt"), ("farmland_rich", "soil_humus")):
        b[name] = {"model": "faces", "faces": {"up": name + "_top", "side": side, "down": side}}
    b["hay_bale"] = {"model": "faces", "faces": {"side": "hay_bale_side", "up": "hay_bale_top", "down": "hay_bale_top"}}
    return b
