"""blocks.json entries of the placeholder machine shells from the industry and power shards.

Mirrors `mw_content::shard_blocks`: `block` entries of the `industry-` and `power-` groups listed in
`shard_items/groups.rs`, minus those with a `placement` field (outcrops), plus the `block` entries of the
`logistics-*-later` and `tools-*-later` groups (`mw_content::logistics_blocks::later_blocks`). Every shell reuses one of
four existing machine texture sets; parts of the large power plants use the role sets of `pack_plant_parts`.
"""
import json
import re
from pathlib import Path

from pack_plant_parts import plant_entry, plant_look, plant_twins, window_entry

ROOT = Path(__file__).resolve().parent.parent
CONTENT = ROOT / "crates" / "mw-content"


def look_of(group):
    if group.startswith(("logistics-", "tools-")):  # later logistics and tools blocks are placeholder cubes (`mw_content::logistics_blocks::later_blocks`)
        return "cooling_rack"
    if group.startswith("industry-structures"):
        return "cooling_rack"
    if group.startswith("industry-"):
        return "assembler"
    if group in ("power-energy-storage", "power-pumped-storage"):
        return "battery"
    return "generator"


def shell_blocks():
    """Keys (without the base: prefix) in registration order, mapped to their entry."""
    groups = re.findall(r'group!\("([a-z0-9-]+)"\)', (CONTENT / "src/shard_items/groups.rs").read_text(encoding="utf-8"))
    out = {}
    for group in groups:
        later_logistics = group.startswith(("logistics-", "tools-")) and (group.endswith("-later") or "-later-" in group)
        if not (group.startswith(("industry-", "power-")) or later_logistics):
            continue
        shard = json.loads((CONTENT / "data/shards" / group / "shard.json").read_text(encoding="utf-8"))
        tex = look_of(group)
        for e in shard["entries"]:
            if e["kind"] != "block" or "placement" in e.get("fields", {}):
                continue
            key = e["id"].split(":", 1)[1]
            part = plant_look(key)  # parts of the large plants get a role look of their own
            if key == "shell_window":
                out.setdefault(key, window_entry())
                continue
            out.setdefault(key, plant_entry(part) if part else {"model": "faces", "faces": {
                "front": tex + "_front", "side": tex + "_side", "up": tex + "_top", "down": tex + "_top"}})
    for key, entry in plant_twins().items():  # `_ready` / `_lit` twins of the glow parts
        out.setdefault(key, entry)
    return out
