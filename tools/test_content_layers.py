"""数据内核只提供接口，默认包的具体名称、物品表和生成物由外层维护。"""

import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from project_files import ROOT


class ContentLayers(unittest.TestCase):
    def test_default_pack_is_absent_from_data_kernel(self):
        content = re.compile(
            r"mw[-_](?:machine|vault|sandbox|content|logistics)|machine_blocks|vault_|resonite"
            r"|base:(?:press|crusher|cable|wire|pipe|fluid_pipe)|库网|共振晶|管线|机器", re.I
        )
        for name in ("mw-items", "mw-world", "mw-worldgen"):
            package = ROOT / "crates" / name
            for path in (package / "Cargo.toml", *(package / "src").rglob("*.rs")):
                with self.subTest(path=path.relative_to(ROOT)):
                    self.assertNotRegex(path.read_text(encoding="utf-8"), content)
        self.assertFalse(list((ROOT / "crates/mw-items/data").glob("*.json")))

    def test_vault_generator_only_writes_the_owning_package(self):
        # 在新进程中生成，避免配方生成器的全局列表污染下一次调用。
        with tempfile.TemporaryDirectory() as tmp:
            prefix = Path("crates/mw-vault")
            root = Path(tmp)
            for sub in ("data", "src"):
                (root / prefix / sub).mkdir(parents=True)
            subprocess.run(
                [sys.executable, "-B", "-S", "-c",
                 "import sys, pathlib, gen_vault_data as g\n"
                 "g.ROOT = pathlib.Path(sys.argv[1])\ng.main()", tmp],
                cwd=ROOT / "tools", check=True,
            )
            generated = {p.relative_to(root) for p in root.rglob("*") if p.is_file()}
            self.assertEqual(generated, {prefix / name for name in (
                "data/vault_items.json", "data/vault_recipes.json", "src/vault_table.rs",
            )})
            for name in generated:
                with self.subTest(name=name):
                    self.assertEqual((root / name).read_bytes(), (ROOT / name).read_bytes())
