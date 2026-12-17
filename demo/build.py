"""Build a single offline page with an embedded copy of the native factory core."""
import argparse
import base64
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
TARGET = "wasm32-unknown-unknown"


def build(output=None):
    subprocess.run(
        ["cargo", "build", "--lib", "--release", "--locked", "-p", "mw-demo", "--target", TARGET],
        check=True, cwd=ROOT,
    )
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"], cwd=ROOT,
    )
    target = Path(json.loads(metadata)["target_directory"])
    binary = target / TARGET / "release/mw_demo.wasm"
    payload = base64.b64encode(binary.read_bytes()).decode("ascii")
    scripts = ["renderer.js", "island.js", "machines.js", "session.js", "game.js", "interface.js", "play.js"]
    js = "\n".join((HERE / name).read_text(encoding="utf8") for name in scripts)
    if js.count("/*WASM*/") != 1 or "</script" in js.lower():
        raise ValueError("invalid script template")
    html = (HERE / "shell.html").read_text(encoding="utf8")
    css = (HERE / "style.css").read_text(encoding="utf8")
    html = html.replace("/*STYLE*/", css).replace("/*SCRIPT*/", js.replace("/*WASM*/", payload))
    output = output or target / "mw-demo.html"
    output.write_text(html, encoding="utf8")
    print(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path)
    build(parser.parse_args().output)
