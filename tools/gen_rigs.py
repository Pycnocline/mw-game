"""Write the sample machine rigs as a texture layer: `gen_rigs.py <directory>`.

The directory becomes a pack without a block table, so `MW_PACK=<directory>` lays its
tiles over the default pack; `rigs.json` beside them is what a capture scene names."""
import importlib
import json
import sys
from pathlib import Path

from pack_rig_tiles import tiles

MANIFEST = {"format_version": 1, "id": "machine_rigs", "name": "Machine rigs", "version": "1.0.0", "tile_size": 16,
            "authors": ["mw-game contributors"], "license": "Project asset, produced by tools/gen_rigs.py"}


def rigs():
    # 按文件名找，新加一组机器造型只要加一个 pack_rigs_*.py。
    names = sorted(path.stem for path in Path(__file__).resolve().parent.glob("pack_rigs_*.py"))
    packs = [importlib.import_module(name) for name in names]
    makers = {name: make for pack in packs for name, make in pack.RIGS.items()}
    if len(makers) != sum(len(pack.RIGS) for pack in packs):
        raise ValueError("two rigs share a name")
    return {name: make() for name, make in makers.items()}


def tidy(value):
    if isinstance(value, float):
        return round(value, 4)
    if isinstance(value, dict):
        return {k: tidy(v) for k, v in value.items()}
    return [tidy(v) for v in value] if isinstance(value, list) else value


def dump(shapes):
    """一个造型一行，两个分支各加造型时能自动合并。"""
    lines = (f"{json.dumps(name)}:{json.dumps(tidy(shapes[name]), sort_keys=True, separators=(',', ':'))}" for name in sorted(shapes))
    return "{\n" + ",\n".join(lines) + "\n}\n"


def write(out):
    textures = out / "textures/block"
    textures.mkdir(parents=True, exist_ok=True)
    (out / "pack.json").write_text(json.dumps(MANIFEST, indent=2) + "\n", encoding="utf-8")
    (out / "rigs.json").write_text(dump(rigs()), encoding="utf-8")
    for name, image in tiles().items():
        image.save(textures / f"{name}.png")


if __name__ == "__main__":
    write(Path(sys.argv[1]))
