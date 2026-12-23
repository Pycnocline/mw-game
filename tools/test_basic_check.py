"""PR 基本检查只挑改到的包和直接依赖它们的包。"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "ci"))
import basic  # noqa: E402

KNOWN = {
    "core": ("crates/core", set()),
    "middle": ("crates/middle", {"core"}),
    "far": ("crates/far", {"middle"}),
    "app": ("client/app", {"core"}),
}


class BasicCheckTest(unittest.TestCase):
    def test_changed_package_and_its_direct_dependents(self):
        changed = ["crates/core/src/lib.rs"]
        self.assertEqual(basic.affected(changed, KNOWN, "root"), ["core", "middle"])
        self.assertEqual(basic.affected(changed, KNOWN, "client"), ["app"])
        self.assertEqual(basic.affected(changed, KNOWN, "network"), [])

    def test_documents_and_data_compile_nothing(self):
        changed = ["crates/core/README.md", "crates/core/data/items.json", "docs/guides/collaboration.md"]
        self.assertEqual(basic.affected(changed, KNOWN, "root"), [])

    def test_toolchain_change_checks_the_whole_workspace(self):
        changed = ["client/rust-toolchain.toml"]
        self.assertEqual(basic.affected(changed, KNOWN, "client"), ["app"])
        self.assertEqual(basic.affected(changed, KNOWN, "root"), [])

    def test_wide_coordinates_are_checked_only_for_converted_packages(self):
        known = basic.packages()
        for workspace, ready in basic.WIDE.items():
            self.assertEqual({basic.workspace_of(known[name][0]) for name in ready}, {workspace})
        wide = [c for c in basic.commands("lint", ["mw-world"], known) if "mw-coord/wide" in c]
        self.assertEqual(len(wide), 1)
        self.assertEqual([c for c in basic.commands("lint", ["mw-play"], known) if "mw-coord/wide" in c], [])

    def test_factory_content_changes_also_assemble_the_server_factory(self):
        known = {"mw-content": ("crates/mw-content", set()), "mw-network": ("network", set())}
        data = ["crates/mw-content/data/shell_chem.json"]
        self.assertTrue(basic.server_smoke(data, known, []))
        self.assertFalse(basic.server_smoke(data, known, ["mw-network"]))
        self.assertFalse(basic.server_smoke(["crates/mw-world/src/lib.rs"], known, []))

    def test_real_manifests_are_readable(self):
        known = basic.packages()
        self.assertIn("mw-play", known)
        self.assertIn("mw-play", basic.affected(["client/play/src/lib.rs"], known, "client"))


if __name__ == "__main__":
    unittest.main()
