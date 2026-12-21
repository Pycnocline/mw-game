"""Block item icons composed from the block's own tiles (docs/design/art/item-icons.md, section 2).

Runs after the block textures and `blocks.json` exist. Plain `faces` blocks become isometric cubes, `cross` plants a flat icon;
machines and other multi-part blocks keep their hand-drawn icons."""
import json
from pathlib import Path

from PIL import Image

from pack_iso import iso_cube
from pack_palette import TILE


def _tile(root, name, size):
    path = root / "textures" / "block" / (name + ".png")
    if not path.is_file():
        return None
    img = Image.open(path).convert("RGBA")
    if img.width != img.height:  # animated strip: first frame
        img = img.crop((0, 0, img.width, img.width))
    return img if img.width == size else img.resize((size, size), Image.NEAREST)


def _faces(faces):
    """top, left, right texture names following the icon rule: left = front or side."""
    def pick(*keys):
        face = next((faces[k] for k in keys if k in faces), None)
        return face.get("texture") if isinstance(face, dict) else face

    return pick("up", "all", "top"), pick("front", "side", "all"), pick("side", "all")


def block_icons(root, items, skip, size=TILE):
    """Isometric icons for every block-category item whose key is a plain faces block."""
    blocks = json.loads((root / "blocks.json").read_text(encoding="utf-8"))["blocks"]
    out = {}
    for item in items:
        key = item["key"]
        entry = blocks.get("base:" + key)
        if key in skip or item["category"] != "block" or not entry:
            continue
        if entry.get("model") == "cross":  # plants: the plant's own tile as a flat icon
            tile = _tile(root, entry.get("texture", ""), size)
            if tile:
                out[key] = tile
            continue
        if entry.get("model") != "faces":
            continue
        top, left, right = (_tile(root, n, size) if isinstance(n, str) else None for n in _faces(entry["faces"]))
        if top and left and right:
            out[key] = iso_cube(top, left, right)
    return out
