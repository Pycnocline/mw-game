"""Writes the surface maps `<tile>_m.png` of a pack, and finds the blocks whose tiles glow.

Runs after the color tiles are on disk and only reads those, so it depends on no painter."""
from functools import lru_cache
from pathlib import Path

from PIL import Image

from pack_palette import save
from pack_surface_rules import surface_of
from pack_tech_blocks import surface_looks

# Shipped so far. The rest follows once the renderer reads the maps and these look right in the game.
SAMPLES = ("stone", "deco_stone_brick", "planks", "iron_block", "ore_gold", "sand", "silt", "dirt", "grass_top", "grass_side_overlay",
           "leaves", "leaves_clump", "glass", "industrial_lamp", "lamp_glow", "generator_front", "tech_brass_control_heat_amber_t2")
SCREEN = 0.35  # glow strength of signs, screens and lamp fields on blocks that do not light the world; the others use 1


def maps(tiles, blocks, classic_dir=None, painted=lambda name: True):
    """Name -> surface map of every color tile in the directory `tiles`. A pack with its own art passes the 16 px
    tiles as `classic_dir` and says with `painted` which tiles it painted itself."""
    looks, source = surface_looks(blocks), Path(classic_dir or tiles)

    @lru_cache(None)
    def classic(name):
        return Image.open(source / (name + ".png")).convert("RGBA")

    out = {}
    for path in sorted(Path(tiles).glob("*.png")):
        if not path.stem.endswith("_m"):
            found = surface_of(path.stem, Image.open(path).convert("RGBA"), classic, painted(path.stem), looks)
            if found:
                out[path.stem] = found
    return out


def write_maps(tiles, found, names=SAMPLES):
    for old in Path(tiles).glob("*_m.png"):
        old.unlink()
    for name in names:
        save(found[name], Path(tiles) / (name + "_m.png"))


def _textures(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, (dict, list)):
        for part in value.values() if isinstance(value, dict) else value:
            yield from _textures(part)


def with_emission(blocks, found):
    """`blocks` with `emission` on those that show something glowing but do not light the world."""
    glowing = {name for name, img in found.items() if img.getchannel("B").getextrema()[1] > 0}
    drawn = ("faces", "parts", "texture", "core", "arm", "bushy")
    return {key: {**spec, "emission": SCREEN} if "light" not in spec and glowing & set(_textures([spec.get(k) for k in drawn])) else spec
            for key, spec in blocks.items()}
