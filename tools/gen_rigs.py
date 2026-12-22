"""Write the sample machine rigs as a texture layer: `gen_rigs.py <directory>`.

The directory becomes a pack without a block table, so `MW_PACK=<directory>` lays its
tiles over the default pack; `rigs.json` beside them is what a capture scene names."""
import json
import sys
from pathlib import Path

import pack_rigs_ages
import pack_rigs_large
import pack_rigs_medium
import pack_rigs_small
import pack_rigs_steel
import pack_rigs_vast
import pack_rigs_works
from pack_rig_tiles import tiles

MANIFEST = {"format_version": 1, "id": "machine_rigs", "name": "Machine rigs", "version": "1.0.0", "tile_size": 16,
            "authors": ["mw-game contributors"], "license": "Project asset, produced by tools/gen_rigs.py"}


def rigs():
    makers = {**pack_rigs_small.RIGS, **pack_rigs_medium.RIGS, **pack_rigs_large.RIGS, **pack_rigs_ages.RIGS, **pack_rigs_vast.RIGS,
              **pack_rigs_works.RIGS, **pack_rigs_steel.RIGS}
    return {name: make() for name, make in makers.items()}


def tidy(value):
    if isinstance(value, float):
        return round(value, 4)
    if isinstance(value, dict):
        return {k: tidy(v) for k, v in value.items()}
    return [tidy(v) for v in value] if isinstance(value, list) else value


def write(out):
    textures = out / "textures/block"
    textures.mkdir(parents=True, exist_ok=True)
    (out / "pack.json").write_text(json.dumps(MANIFEST, indent=2) + "\n", encoding="utf-8")
    (out / "rigs.json").write_text(json.dumps(tidy(rigs()), sort_keys=True, separators=(",", ":")) + "\n", encoding="utf-8")
    for name, image in tiles().items():
        image.save(textures / f"{name}.png")


if __name__ == "__main__":
    write(Path(sys.argv[1]))
