"""Validation of models/icons.json for tools/check_pack.py."""
import json
from pathlib import Path

from PIL import Image


def check_icons(pack, errors, size):
    """models/icons.json: sorted unique keys, each texture present at the pack tile size."""
    try:
        data = json.loads((Path(pack) / "models" / "icons.json").read_text(encoding="utf-8"))
    except ValueError as err:
        errors.append(f"icons.json: {err}")
        return
    if data.get("cell") != size:
        errors.append("icons.json: cell must equal tile_size")
    keys = [i.get("key") for i in data.get("icons", [])]
    if keys != sorted(set(keys)):
        errors.append("icons.json: keys must be unique and sorted")
    for i in data.get("icons", []):
        got = _size(Path(pack) / "textures" / (str(i.get("texture", "")) + ".png"))
        if got != (size, size):
            errors.append(f"icons.json: {i.get('key')} icon missing or not {size}x{size}")


def _size(path):
    if not path.is_file():
        return None
    with Image.open(path) as im:
        return im.size
