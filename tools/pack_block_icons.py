"""Block item icons composed from the block's own tiles (docs/design/art/item-icons.md, section 2).

Runs after the block textures and `blocks.json` exist. Blocks built from boxes show those boxes, plain
`faces` blocks become isometric cubes, `cross` plants a flat icon; machines and other blocks keep their hand-drawn icons."""
import json
from pathlib import Path

from PIL import Image

from pack_iso import iso_cube
from pack_iso_parts import iso_parts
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


def _modeled(root, entry, size):
    """Icon of a block with its own boxes, or None for flat and templated blocks."""
    parts = entry.get("parts", {})
    boxes = parts.get("boxes")
    if parts.get("core") and parts.get("arm"):  # a run of fence or wire: the core with arms to both sides
        mirrored = [{**b, "from": [16 - b["to"][0], *b["from"][1:]], "to": [16 - b["from"][0], *b["to"][1:]]} for b in parts["arm"]]
        boxes = parts["core"] + parts["arm"] + mirrored
    if not boxes or any("tilt" in b for b in boxes):
        return None
    tiles = {n: _tile(root, n, size) for b in boxes for n in b["faces"].values()}
    return iso_parts(boxes, tiles.get, size)


def block_icons(root, items, skip, size=TILE, props=()):
    """Icons for every block-category item, plus the blocks named in `props` whatever their category."""
    blocks = json.loads((root / "blocks.json").read_text(encoding="utf-8"))["blocks"]
    out = {}
    keys = [i["key"] for i in items if i["category"] == "block" and i["key"] not in skip]
    for key in [*keys, *props]:
        entry = blocks.get("base:" + key)
        if not entry:
            continue
        icon = _modeled(root, entry, size)
        if icon:
            out[key] = icon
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
