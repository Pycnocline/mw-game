"""Writes the modern pack: `python3 -B tools/gen_modern_pack.py [directory]`.

The modern pack is a layer over the default one. It holds block and item textures at 32 px
and a manifest that asks for the modern interface; block table, models, fonts and language
files come from the default pack, so shapes never differ between the two."""
import json
import re
import shutil
import sys
import tempfile
from pathlib import Path

from PIL import Image

import pack_modern as modern
from gen_default_pack import generate
from pack_foliage import clump
from pack_palette import filled, save
from pack_petals import SHEETS
from pack_surfaces import maps, write_maps

SIZE = 32
ROOT = Path(__file__).resolve().parent.parent
DEFAULT = ROOT / "assets/packs/default"
ANIMATED = {"water", "lava"}  # strips with a frame table: the default art stays
# Cracks laid over any block and the skin of creatures keep the default art too.
CAGED = re.compile(r"(industrial|deco|deco_crystal|deco_star|deco_resolver_ring)_lamp")
SHARED = re.compile(r"break_stage_\d+|creature_hurt|creature_\w+_(accent|coat|dark|eye|trim|under)")


def keeps_default(name):
    return name in ANIMATED or bool(SHARED.fullmatch(name))


MANIFEST = {"authors": ["mw-game contributors"], "description": "Flat bright surfaces with soft shapes.", "format_version": 1,
            "id": "modern", "license": "Project asset, produced by tools/gen_modern_pack.py", "name": "Modern",
            "tile_size": SIZE, "ui_theme": "modern", "version": "1.0.0"}


def block_tile(name, source, art):
    """`source(name)` is the 16 px default tile, `art` the default art at the pack's size."""
    if name in SHEETS:
        return art  # already drawn at this size from shapes
    if CAGED.fullmatch(name):  # square panes: their glow follows the default art, and rounded ones would light up the cage
        return source(name).resize((SIZE, SIZE), Image.NEAREST)
    if name.endswith("_clump"):
        return clump(SIZE, modern.tones(source(name[:-6]), name[:-6])[:4], 0.05, 3.1, 2.4, 90, 811)
    if name.endswith("_sward"):  # drawn at this size too, only as dark as the default ground
        return filled(modern.lifted(art))
    if name == "grass_side_overlay":
        return modern.fringe(SIZE, modern.tones(source("grass_top"), "grass_top"))
    if re.fullmatch(r"biome_surface_[a-z_]+_side", name):
        tile = modern.pebbles(SIZE, modern.tones(source("dirt"), "dirt"))
        tile.alpha_composite(modern.fringe(SIZE, modern.tones(source(name[:-5]))))
        return tile
    if re.fullmatch(r"ore_(?!root)[a-z]+", name):
        return modern.ore(source(name), source("stone"), modern.rock(SIZE, modern.tones(source("stone"), "stone")))
    paint = modern.painter(name)
    return paint(SIZE, modern.tones(source(name), name)) if paint else modern.polish(art)


def painted(name):
    """Whether this pack paints the tile itself instead of polishing the default drawing."""
    return bool(name.endswith(("_clump", "_sward")) or name in ("grass_side_overlay", "lantern_side", "lantern_side_hung") or re.fullmatch(r"biome_surface_[a-z_]+_side|ore_(?!root)[a-z]+", name)
                or modern.painter(name))


def write(out):
    out = Path(out)
    with tempfile.TemporaryDirectory() as tmp:
        def source(name):
            return Image.open(DEFAULT / "textures/block" / (name + ".png")).convert("RGBA")

        generate(tmp, SIZE, lambda name, art: block_tile(name, source, art.convert("RGBA")))
        for kind in ("block", "item"):
            shutil.rmtree(out / "textures" / kind, ignore_errors=True)
            for path in sorted((Path(tmp) / "textures" / kind).glob("*.png")):
                if keeps_default(path.stem) or path.stem.endswith("_m"):
                    continue
                art = Image.open(path).convert("RGBA")
                save(modern.polish(art) if kind == "item" else art, out / "textures" / kind / path.name)
    table, tiles = json.loads((DEFAULT / "blocks.json").read_text(encoding="utf-8"))["blocks"], out / "textures/block"
    write_maps(tiles, maps(tiles, table, DEFAULT / "textures/block", painted))
    (out / "pack.json").write_text(json.dumps(MANIFEST, indent=2, sort_keys=True, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    write(sys.argv[1] if len(sys.argv) > 1 else ROOT / "assets/packs/modern")
