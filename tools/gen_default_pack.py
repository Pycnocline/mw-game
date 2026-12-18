"""Writes the default resource pack. Output is deterministic: running it twice
gives byte-identical files. Usage: python3 -B tools/gen_default_pack.py [DIR]"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pack_font import build as build_font
from pack_gui import gui_tiles
from pack_extra import extra_tiles
from pack_items import item_icons
from pack_machines import machine_tiles
from pack_manifest import write_manifests
from pack_palette import save
from pack_terrain import terrain_tiles, water_frames


def generate(out):
    out = Path(out)
    tiles = {**terrain_tiles(), **machine_tiles(), **extra_tiles()}
    for name, img in tiles.items():
        save(img, out / "textures" / "block" / (name + ".png"))
    save(water_frames(), out / "textures" / "block" / "water.png")
    for name, img in item_icons(tiles).items():
        save(img, out / "textures" / "item" / (name + ".png"))
    for name, img in gui_tiles().items():
        save(img, out / "textures" / "gui" / (name + ".png"))
    atlas, advance = build_font()
    save(atlas, out / "font" / "default.png")
    write_manifests(out, advance)


if __name__ == "__main__":
    generate(sys.argv[1] if len(sys.argv) > 1 else "assets/packs/default")
