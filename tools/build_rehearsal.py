"""Build the offline-rehearsal module to web/rehearsal.wasm (served by the gateway).

Put a copy next to the game or server executable as rehearsal.wasm, or point
MW_REHEARSAL_WASM at it.
"""
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parent.parent
TARGET = "wasm32-unknown-unknown"


def build():
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "-p", "mw-rehearsal-web", "--target", TARGET],
        check=True, cwd=ROOT,
    )
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"], cwd=ROOT))
    wasm = Path(meta["target_directory"]) / TARGET / "release/mw_rehearsal_web.wasm"
    out = ROOT / "web/rehearsal.wasm"
    shutil.copyfile(wasm, out)
    print(f"{out} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    build()
