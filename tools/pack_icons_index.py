"""models/icons.json: the sorted list of item icons the renderer packs into its
icon atlas. Keys are the texture file names with the `base:` namespace; an item
without a readable icon simply has no entry."""
import json
from pathlib import Path


def write_icons(out, size, stand_ins):
    """List every textures/item/*.png of the pack at `out`, sorted by key. `stand_ins` maps the
    items that only the interface draws in full to the icon shown when they are dropped."""
    out = Path(out)
    icons = [{"key": "base:" + p.stem, "texture": "item/" + stand_ins.get(p.stem, p.stem)}
             for p in sorted((out / "textures" / "item").glob("*.png"))]
    path = out / "models" / "icons.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps({"format": 1, "cell": size, "icons": icons}, indent=2) + "\n", encoding="utf-8")
