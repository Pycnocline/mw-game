"""Build the seed previewer to WebAssembly and copy it next to web/seed.html."""
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parent.parent
TARGET = "wasm32-unknown-unknown"


def build():
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "-p", "mw-seed-preview", "--target", TARGET],
        check=True, cwd=ROOT,
    )
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"], cwd=ROOT))
    wasm = Path(meta["target_directory"]) / TARGET / "release/mw_seed_preview.wasm"
    out = ROOT / "web/seed-preview.wasm"
    shutil.copyfile(wasm, out)
    print(f"{out} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    build()
