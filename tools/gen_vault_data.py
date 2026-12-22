"""Writes the vault network item and recipe tables and the block name table.
Usage: python3 -B tools/gen_vault_data.py   (run from the repository root)"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vault_recipes_blocks
import vault_recipes_data as rd
from pack_palette import RAMPS
from vault_blocks_data import HIGH_DEVICES, DEVICES, DYED_LINES, FAMILIES, GLASS, LINES, ORES, PLAIN, SHAPED, TIERS
from vault_items_data import HIGH_ITEMS, ITEMS

ROOT = Path(__file__).resolve().parent.parent


# 目录里的物品底色是稳定数据，迁移夹具逐项核对；贴图调色改了，它不跟着变。
SWATCHES = {"slate": (0x78, 0x7E, 0x99, 255)}


def color(ramp):
    r, g, b, _ = SWATCHES.get(ramp) or RAMPS[ramp][3]
    return r << 16 | g << 8 | b


def items():
    out = []
    for key, name, cat, _, accent, stack in ITEMS:
        out.append({"key": "vault_" + key, "name": name, "category": cat, "max_stack": stack,
                    "color": color(accent)})
    block_rows = [(k, n, "device" if u else "block", a) for k, n, _, a, u in DEVICES + TIERS]
    block_rows += [(k, n, "block", a) for k, n, a in LINES + ORES + GLASS]
    block_rows += [(k, n, "block", a) for k, n, a, _ in PLAIN]
    for stem, name, a in FAMILIES:
        block_rows.append((stem, name, "block", a))
        block_rows += [(f"{stem}_{s}", name + n, "block", a) for s, n in SHAPED]
    for key, name, cat, accent in block_rows:
        out.append({"key": "vault_" + key, "name": name, "category": cat, "max_stack": 64,
                    "color": color(accent)})
    for key, name, cat, _, accent, stack in HIGH_ITEMS:
        out.append({"key": "vault_" + key, "name": name, "category": cat, "max_stack": stack,
                    "color": color(accent)})
    for key, name, _, accent, usable in HIGH_DEVICES:
        out.append({"key": "vault_" + key, "name": name, "category": "device" if usable else "block",
                    "max_stack": 64, "color": color(accent)})
    return out


def write(path, data):
    path.write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


def block_rows():
    """(name, look, solid, opaque, usable, emission, break_ms) for every vault block."""
    rows = []
    for key, _, look, _, usable in DEVICES + TIERS:
        rows.append((key, look.capitalize(), True, True, usable, 0, 1500))
    rows += [(k, "Cube", True, False, False, 0, 800) for k, _, _ in LINES]
    rows += [(k, "Cube", True, True, False, 0, 3000) for k, _, _ in ORES]
    for stem, _, _ in FAMILIES:
        rows.append((stem, "Cube", True, True, False, 0, 1500))
        rows += [(f"{stem}_{s}", "Cube", True, False, False, 0, 1500) for s, _ in SHAPED]
    for key, _, _, level in PLAIN:
        rows.append((key, "Cube", True, True, False, level, 1000))
    rows += [(k, "Cube", True, False, False, 0, 600) for k, _, _ in GLASS]
    for key, _, look, _, usable in HIGH_DEVICES:
        rows.append((key, look.capitalize(), True, True, usable, 0, 1500))
    rows += [(k, "Cube", True, False, False, 0, 800) for k, _ in DYED_LINES]
    return rows


def rust_table():
    lines = ["//! Table written by tools/gen_vault_data.py from the vault catalog. Edit the catalog, not this file.",
             "", "use crate::vault_blocks::{Look, Row};", "",
             "#[rustfmt::skip]", "pub(crate) const ROWS: &[Row] = &["]
    for k, look, solid, opaque, usable, emit, ms in block_rows():
        lines.append(f'    Row::new("vault_{k}", Look::{look}, {str(solid).lower()}, {str(opaque).lower()}, '
                     f'{str(usable).lower()}, {emit}, {ms}),')
    lines += ["];", ""]
    return "\n".join(lines)


def main():
    for fn in (rd.materials, rd.cells, rd.tools, rd.decor, vault_recipes_blocks.devices):
        fn()
    data = ROOT / "crates" / "mw-vault" / "data"
    write(data / "vault_items.json", {"items": items()})
    write(data / "vault_recipes.json", {"recipes": rd.OUT})
    (ROOT / "crates" / "mw-vault" / "src" / "vault_table.rs").write_text(rust_table(), encoding="utf-8")


if __name__ == "__main__":
    main()
