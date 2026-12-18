"""Native-land world content: seven biome surfaces, birch/pine/steam-forest trees,
loam topsoil, a shrub, a crystal seed and a planter bed. Block names match
`docs/design/world/content.md`. Surfaces are untinted, with clearly different top
faces; their sides reuse the dirt texture. Deterministic pixel art on the 16 px tile."""
from pack_palette import RAMPS, TILE, fbm, h, new_tile, noise_tile, pick, ramp

SURFACES = ("highland", "riverbank", "wetland", "gravel_flat", "snow_ridge", "dry_steppe", "boreal")
TREES = ("birch", "pine", "steam")
BIRCH = ramp("#5a5560", "#8a8590", "#c4c0c4", "#e4e2e0", "#f6f4f0")
PINE = ramp("#2a1c1e", "#44281f", "#63392a", "#82503a", "#a06c4c")
STEAM = ramp("#2a3a40", "#3d5560", "#587480", "#7e9aa4", "#b0c8ce")
STRAW = ramp("#6e5a2a", "#8f7838", "#b09a4a", "#cdb860", "#e6d484")
MOSSY = ramp("#16322c", "#244a3e", "#34664c", "#4c8458", "#74a870")
NEEDLE = ramp("#1a2c26", "#263f35", "#35523f", "#4a6a4a", "#6a8a5a")
GRAVEL = ramp("#4a4c58", "#666874", "#868892", "#a4a6ae", "#c4c6cc")


def _speckle(img, seed, colors, chance):
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, seed) > 1 - chance:
                img.putpixel((x, y), colors[int(h(y, x, seed + 1) * len(colors))])


def surface_tiles():
    hl = noise_tile(RAMPS["leaf"], 601, bias=-0.05, contrast=1.1)
    _speckle(hl, 602, (RAMPS["slate"][3], RAMPS["slate"][4]), 0.06)  # outcrop chips on short grass
    rb = noise_tile(RAMPS["sand"], 603, contrast=0.9)
    _speckle(rb, 604, (RAMPS["leaf"][2], RAMPS["leaf"][3], GRAVEL[3]), 0.16)  # grass flecks and pebbles
    wl = noise_tile(MOSSY, 605, contrast=1.2)
    for y in range(TILE):
        for x in range(TILE):
            if fbm((x * 5) // 3, (y * 5) // 3, 606) < 0.28:
                wl.putpixel((x, y), RAMPS["water"][1 + (x + y) % 2])  # standing water pockets
    gf = noise_tile(GRAVEL, 607, contrast=1.3)
    for y in range(TILE):
        for x in range(TILE):
            if h(x // 3, y // 3, 608) > 0.55 and (x % 3 == 2 or y % 3 == 2):
                gf.putpixel((x, y), GRAVEL[0])  # flat stones with dark joints
    sr = noise_tile(RAMPS["snow"], 609, contrast=0.8)
    for y in range(TILE):
        for x in range(TILE):
            if (x + y * 2) % 7 == 0 and h(x, y, 610) > 0.35:
                sr.putpixel((x, y), RAMPS["frost"][3])  # wind-carved ripples
    ds = noise_tile(STRAW, 611, contrast=1.1)
    for x in range(0, TILE, 3):
        for y in range(int(h(x, 0, 612) * 8), TILE, 5):
            ds.putpixel((x, y), STRAW[0])  # dry stalks
    bo = noise_tile(NEEDLE, 613, contrast=1.2)
    _speckle(bo, 614, (RAMPS["bark"][3], RAMPS["bark"][4], RAMPS["wood"][2]), 0.14)  # fallen needles
    return {f"biome_surface_{n}": t for n, t in zip(SURFACES, (hl, rb, wl, gf, sr, ds, bo))}


def _log(colors, seed, twist=0, pale=False):
    side, top = new_tile(), new_tile()
    for y in range(TILE):
        for x in range(TILE):
            xx = x + int(twist * fbm(x, y, seed + 3) * 3)
            grain = 0.35 * (1 if xx % 4 in (0, 1) else 0.2) + h(x, y // 2, seed) * 0.3
            if pale and h(x // 2, y // 3, seed + 5) > 0.82:
                grain = 0.0  # dark birch bark scars
            side.putpixel((x, y), pick(colors, grain + (0.1 if pale else 0)))
            d = max(abs(x - 7.5), abs(y - 7.5))
            ring = 0.5 + 0.3 * (1 if int(d) % 3 == 0 else -0.4) + h(x, y, seed + 7) * 0.15
            top.putpixel((x, y), pick(colors if d > 6 else RAMPS["wood"], ring))
    return side, top


def _leaves(kind):
    img = new_tile()
    seed = {"birch": 631, "pine": 641, "steam": 651}[kind]
    gaps = {"birch": 0.28, "pine": 0.18, "steam": 0.22}[kind]
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, seed) <= gaps:
                continue
            v = fbm(x, y, seed + 1)
            if kind == "pine" and (x + y) % 4 == 0:
                v -= 0.25  # needle rows
            if kind == "steam" and (x // 3 + y // 3) % 2 == 0:
                v += 0.18  # broad lobes
            img.putpixel((x, y), pick(RAMPS["gray_tint"], v + {"birch": 0.12, "pine": -0.2, "steam": 0.0}[kind]))
    return img


def tree_tiles():
    tiles = {}
    for name, colors, twist, pale in (("birch", BIRCH, 0, True), ("pine", PINE, 0, False), ("steam", STEAM, 1, False)):
        side, top = _log(colors, 621 + len(tiles), twist, pale)
        tiles[f"log_{name}_side"], tiles[f"log_{name}_top"] = side, top
        tiles[f"leaves_{name}"] = _leaves(name)
    return tiles


def topsoil_loam():
    img = noise_tile(RAMPS["soil"], 661, bias=-0.15, contrast=1.1)
    _speckle(img, 662, (RAMPS["bark"][0], RAMPS["bark"][1]), 0.18)  # rich humus
    _speckle(img, 664, (RAMPS["wood"][3],), 0.03)
    return img


def shrub():
    img = new_tile()
    for y in range(5, 16):
        half = 2 + min(5, (y - 5) // 1 if y < 9 else 5 - (y - 9) // 3)
        for x in range(8 - half, 8 + half):
            v = fbm(x, y, 671) + (0.2 if y < 8 else 0)
            img.putpixel((x, y), pick(RAMPS["leaf"], v))
    for x, y in ((6, 8), (10, 10), (8, 12), (5, 11)):  # berries
        img.putpixel((x, y), RAMPS["crystal"][3])
    for x in range(7, 9):
        img.putpixel((x, 15), RAMPS["bark"][2])
    return img


def crystal_seed():
    """Dark slate block with a glowing crystal cluster; a light source."""
    img = noise_tile(RAMPS["slate"], 681, contrast=1.1)
    cr = RAMPS["violet"]
    for cx, top, w in ((6, 3, 3), (10, 6, 2), (8, 9, 3)):
        for y in range(top, top + 6):
            for x in range(cx - w // 2, cx + (w + 1) // 2):
                if 0 <= x < TILE:
                    img.putpixel((x, y), cr[4] if x == cx - w // 2 else cr[3] if y < top + 3 else cr[2])
    return img


def planter_bed():
    """Wooden frame, soil with seedling hints on top."""
    top, side = new_tile(), new_tile()
    for y in range(TILE):
        for x in range(TILE):
            frame = min(x, y, 15 - x, 15 - y) < 2
            top.putpixel((x, y), pick(RAMPS["wood"], 0.4 + h(x, y, 691) * 0.3) if frame
                         else pick(RAMPS["soil"], 0.2 + h(x, y, 692) * 0.4))
            band = y < 3 or y > 12
            side.putpixel((x, y), pick(RAMPS["wood"], 0.5 + h(x, y, 693) * 0.25) if band
                          else pick(RAMPS["soil"], 0.15 + h(x, y, 694) * 0.3))
    for x, y in ((4, 5), (8, 9), (11, 4), (5, 11)):
        top.putpixel((x, y), RAMPS["leaf"][3])
        top.putpixel((x, y - 1), RAMPS["leaf"][4])
    return top, side


def world_tiles():
    tiles = {**surface_tiles(), **tree_tiles(), "topsoil_loam": topsoil_loam(), "shrub": shrub(),
             "crystal_seed": crystal_seed()}
    tiles["planter_bed_top"], tiles["planter_bed_side"] = planter_bed()
    return tiles


def world_blocks():
    b = {f"biome_surface_{n}": {"model": "faces", "faces": {"up": f"biome_surface_{n}", "side": "dirt", "down": "dirt"}}
         for n in SURFACES}
    for n in TREES:
        b[f"log_{n}"] = {"model": "faces", "faces": {"side": f"log_{n}_side", "up": f"log_{n}_top", "down": f"log_{n}_top"}}
        b[f"leaves_{n}"] = {"model": "faces", "render": "cutout",
                            "faces": {"all": {"texture": f"leaves_{n}", "tint": "foliage"}}}
    b["topsoil_loam"] = {"model": "faces", "faces": {"all": "topsoil_loam"}}
    b["shrub"] = {"model": "cross", "render": "cutout", "texture": "shrub"}
    b["crystal_seed"] = {"model": "faces", "faces": {"all": "crystal_seed"}, "light": {"level": 4, "color": "#a68cf4"}}
    b["planter_bed"] = {"model": "faces", "faces": {"up": "planter_bed_top", "side": "planter_bed_side", "down": "planter_bed_side"}}
    return b
