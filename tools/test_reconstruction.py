"""离线样本工具只服务客户端，游戏缺省构建不应开启采集。"""
from pathlib import Path
import tomllib
import unittest

import check_structure as checks


class ReconstructionTests(unittest.TestCase):
    def test_offline_reconstruction_boundary(self):
        name = "mw-lab-reconstruction"
        self.assertIn(name, checks.CLIENT_RUNTIME)
        path, deps = checks.PACKAGES[name]
        self.assertEqual(path, "client/lab/reconstruction")
        self.assertEqual(deps, {"glam", "half", "mw-graphics", "mw-scene", "mw-world", "serde_json"})
        owners = {owner for owner, (_, allowed) in checks.PACKAGES.items() if name in allowed}
        self.assertEqual(owners, {"mw-desktop"})

    def test_desktop_requires_explicit_capture_feature(self):
        manifest = tomllib.loads(Path("client/desktop/Cargo.toml").read_text(encoding="utf-8"))
        self.assertTrue(manifest["dependencies"]["mw-lab-reconstruction"]["optional"])
        features = manifest["features"]
        self.assertNotIn("reconstruction", features["default"])
        self.assertEqual(features["reconstruction"], ["dep:mw-lab-reconstruction"])
