"""底座依赖检查的锁文件回归样例。"""

from pathlib import Path
import unittest
from unittest.mock import patch

import check_structure as checks


def package(name, *deps, version="1", **fields):
    return dict(name=name, version=version, dependencies=list(deps), **fields)


class FoundationGraphTests(unittest.TestCase):
    def errors(self, *packages):
        return list(checks.locked_errors(packages))

    def test_local_root_is_independent_of_registry_package_order(self):
        local = package("mw-runtime", "helper")
        other = package("mw-runtime", version="2", source="registry+one")
        for roots in ((local, other), (other, local)):
            self.assertTrue(self.errors(*roots, package("helper", "winit")))
            self.assertFalse(self.errors(*roots, package("helper")))
        self.assertFalse(self.errors(package("mw-runtime"), dict(other, dependencies=["winit"])))

    def test_local_and_external_helpers_with_equal_version(self):
        local = package("helper", "mw-mod-power")
        other = package("helper", source="registry+one")
        for helpers in ((local, other), (other, local)):
            self.assertTrue(self.errors(package("mw-power", "helper 1"), *helpers))
            self.assertFalse(self.errors(package("mw-power", "helper 1 (registry+one)"), *helpers))

    def test_registry_sources_and_ambiguous_short_references(self):
        helpers = (package("helper", "tokio", source="registry+one"),
                   package("helper", source="registry+two"))
        for ref in ("helper", "helper 1"):
            self.assertIn("不唯一", self.errors(package("mw-runtime", ref), *helpers)[0])
        self.assertTrue(self.errors(package("mw-runtime", "helper 1 (registry+one)"), *helpers))
        self.assertFalse(self.errors(package("mw-runtime", "helper 1 (registry+two)"), *helpers))

    def test_adapter_never_reaches_hosts_or_their_services(self):
        root = package("mw-mod-power", "helper")
        for target in ("mw-headless", "mw-network", "mw-chat", "mw-session", "mw-bench"):
            with self.subTest(target=target):
                self.assertTrue(self.errors(root, package("helper", target)))
        self.assertFalse(self.errors(package("mw-mod-power", "mw-runtime", "mw-machine"),
                                     package("mw-runtime", "mw-save", "mw-telemetry"),
                                     package("mw-machine", "mw-save"), package("mw-save", "mw-world")))

    def test_orchestration_layer_reaches_adapters_but_nobody_reaches_it(self):
        ok = (package("mw-actions", "mw-runtime", "mw-mod-power", "mw-player"),
              package("mw-runtime", "mw-save"), package("mw-save"), package("mw-player"),
              package("mw-mod-power", "mw-runtime", "mw-machine"), package("mw-machine"))
        self.assertFalse(self.errors(*ok))
        for target in ("mw-network", "mw-chat", "mw-session", "mw-bench"):
            with self.subTest(target=target):
                self.assertTrue(self.errors(package("mw-actions", "helper"), package("helper", target)))
        self.assertTrue(self.errors(package("mw-mod-power", "mw-actions"), package("mw-actions")))
        self.assertTrue(self.errors(package("mw-power", "mw-actions"), package("mw-actions")))
        self.assertTrue(self.errors(package("mw-runtime", "mw-actions"), package("mw-actions")))
        for owner in ("mw-mod-power", "mw-power", "mw-runtime"):
            with self.subTest(owner=owner):
                self.assertTrue(self.errors(package(owner, "helper"), package("helper", "mw-actions"),
                                            package("mw-actions")))
        self.assertTrue(self.errors(package("mw-mod-power", "mw-machine"),
                                    package("mw-machine", "mw-actions"), package("mw-actions")))

    def test_allowlist_cannot_let_adapter_depend_on_mw_actions(self):
        root = Path.cwd().resolve()
        packages = {"mw-mod-a": ("crates/mw-mod-a", {"mw-actions"}),
                    "mw-actions": ("crates/mw-actions", set())}
        with patch.dict(checks.PACKAGES, packages):
            for kind in (None, "dev", "build"):
                dep = {"name": "mw-actions", "rename": "actions", "optional": True,
                       "kind": kind, "path": root / "crates/mw-actions"}
                self.assertTrue(checks.dependency_error("mw-mod-a", dep, root), kind)

    def test_graphics_roots_and_family_boundaries(self):
        root = package("mw-runtime", "helper")
        for name in ("bevy", "glow", "glutin", "softbuffer", "glutin_wgl_sys", "egui-winit",
                     "egui_glow", "winit-core", "wgpu-core"):
            self.assertTrue(self.errors(root, package("helper", name)), name)
        for name in ("glowworm", "bevyish", "ashtray", "smol_str", "winitiate"):
            self.assertFalse(self.errors(root, package("helper", name)), name)
        self.assertFalse(self.errors(package("mw-network", "tokio")))
        self.assertFalse(self.errors(package("mw-graphics", "glow", "wgpu")))

    def test_empty_data_layer_and_sandbox_cannot_acquire_expansions_through_helpers(self):
        for target in ("mw-machine", "mw-logistics", "mw-content", "mw-vault", "mw-sandbox"):
            for owner in ("mw-items", "mw-world", "mw-worldgen", "mw-sandbox"):
                if target != owner:
                    with self.subTest(owner=owner, target=target):
                        self.assertTrue(self.errors(package(owner, "helper"), package("helper", target)))
        self.assertFalse(self.errors(package("mw-content", "mw-vault", "mw-machine"),
                                     package("mw-machine", "mw-sandbox", "mw-items"),
                                     package("mw-vault", "mw-world", "mw-worldgen", "mw-items"),
                                     package("mw-sandbox", "mw-items", "mw-world")))

    def test_enchant_is_pure_and_items_cannot_reach_magic(self):
        root = Path.cwd().resolve()
        self.assertEqual(checks.PACKAGES["mw-enchant"][1], set())
        self.assertIn("mw-enchant", checks.PACKAGES["mw-items"][1])
        self.assertFalse(self.errors(package("mw-items", "mw-enchant"), package("mw-enchant")))
        for target in ("mw-runtime", "mw-mod-magic"):
            self.assertTrue(self.errors(package("mw-enchant", target), package(target)))
        magic_edge = {"name": "mw-magic", "kind": None, "path": root / "crates/mw-magic"}
        self.assertTrue(checks.dependency_error("mw-enchant", magic_edge, root))
        self.assertTrue(checks.dependency_error("mw-items", magic_edge, root))
