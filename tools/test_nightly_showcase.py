"""离线走查 tools/nightly/showcase.sh：cargo 与 zip 用本地替身。"""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "tools" / "nightly" / "showcase.sh"
CARGO = """#!/usr/bin/env bash
[[ $1 == build ]] && exit ${BUILD_EXIT:-0}
while [[ $1 != --out ]]; do shift; done
if [[ -n ${WORLD:-} ]]; then mkdir -p "$2/world" && touch "$2/world/level" "$2/ZONES.md"; fi
echo "${LINE:-ok}"
exit ${RUN_EXIT:-0}
"""


class NightlyShowcase(unittest.TestCase):
    def build(self, **env):
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            (work / "client").mkdir()
            (work / "tools" / "nightly").mkdir(parents=True)
            (work / "tools" / "nightly" / "README-展示世界.txt").write_text("说明")
            bin_dir = work / "bin"
            bin_dir.mkdir()
            for name, text in (("cargo", CARGO), ("zip", '#!/bin/sh\ntouch "$2"\n')):
                (bin_dir / name).write_text(text)
                (bin_dir / name).chmod(0o755)
            env = {**os.environ, "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}", **env}
            code = subprocess.run(["bash", str(SCRIPT), "build", "abc", str(work / "tmp")],
                                  cwd=work, env=env, capture_output=True).returncode
            failures = work / "showcase-failures.txt"
            return (code, (work / "mw-showcase-world.zip").exists(),
                    failures.read_text() if failures.exists() else None)

    def test_pass(self):
        self.assertEqual(self.build(WORLD="1"), (0, True, None))

    def test_failed_check_still_packages_and_lists(self):
        code, packed, failures = self.build(WORLD="1", RUN_EXIT="1", LINE="FAIL 某分区")
        self.assertEqual((code, packed), (0, True))
        self.assertIn("FAIL 某分区", failures)

    def test_build_error_blocks(self):
        code, packed, _ = self.build(WORLD="1", BUILD_EXIT="101")
        self.assertNotEqual(code, 0)
        self.assertFalse(packed)

    def test_no_world_blocks(self):
        code, packed, _ = self.build(RUN_EXIT="1")
        self.assertNotEqual(code, 0)
        self.assertFalse(packed)


if __name__ == "__main__":
    unittest.main()
