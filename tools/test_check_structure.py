from pathlib import Path
import tempfile
import unittest

import check_structure as checks


class SourceTests(unittest.TestCase):
    def test_line_limit_counts_comments_blank_lines_and_unterminated_last_line(self):
        p = Path("tests/sample.rs")
        data = b"// example\r\n" * 299 + b"\r\n"
        self.assertEqual(list(checks.source_errors(p, data)), [])
        errors = list(checks.source_errors(p, data + b"x"))
        self.assertIn("tests", errors[0])
        self.assertIn("301", errors[0])

    def test_byte_limit_after_normalizing_line_endings(self):
        p = Path("demo/interface.js")
        data = ("测" * 8191).encode() + b"xx\r\n"
        self.assertFalse(list(checks.source_errors(p, data)))
        self.assertTrue(list(checks.source_errors(p, data + b"x")))

    def test_explicit_module_edges(self):
        p = Path("lib.rs")
        for code in (b'#[path = "../other.rs"] mod other;', b'include!("../other.rs");'):
            self.assertTrue(list(checks.source_errors(p, code)))
        self.assertFalse(list(checks.source_errors(p, b'include_bytes!("input.json");')))

    def test_demo_entry_points(self):
        for name, code in (
            ("session", b"WebAssembly.compile(bytes)"),
            ("renderer", b"c.getContext('webgl2')"),
        ):
            self.assertFalse(list(checks.source_errors(Path(f"demo/{name}.js"), code)))
            self.assertTrue(list(checks.source_errors(Path("demo/interface.js"), code)))
        for code in (b"commit('order', 100)", b"togglePower()", b"reconnect()"):
            self.assertTrue(list(checks.source_errors(Path("demo/machines.js"), code)))
        self.assertFalse(list(checks.source_errors(Path("demo/machines.js"), b"ctx.restore()")))
        self.assertFalse(list(checks.source_errors(Path("demo/interface.js"), b"c.getContext('2d')")))


class PackageTests(unittest.TestCase):
    root = Path.cwd().resolve()

    def test_factories_compare_against_reference_only_in_tests(self):
        dep = {"name": "mw-industry", "path": self.root / "crates/mw-industry", "kind": "dev"}
        self.assertIsNone(checks.dependency_error("mw-factory", dep, self.root))
        for kind in (None, "build"):
            self.assertTrue(checks.dependency_error("mw-factory", dict(dep, kind=kind), self.root))

    def test_renaming_optional_platform_dependency_does_not_change_direction(self):
        dep = {"name": "mw-demo", "kind": None, "rename": "mw-core",
               "optional": True, "target": "cfg(windows)", "path": self.root / "apps/mw-demo"}
        for package in ("mw-core", "mw-factory", "mw-industry", "mw-network"):
            self.assertTrue(checks.dependency_error(package, dep, self.root))

    def test_reject_unregistered_external_and_spoofed_local_dependencies(self):
        dep = {"name": "mw-core", "kind": None, "path": self.root / "crates/mw-core"}
        self.assertIsNone(checks.dependency_error("mw-industry", dep, self.root))
        for name in ("mw-core", "serde", "window"):
            other = {"name": name, "kind": None, "path": self.root / "apps/mw-demo"}
            self.assertTrue(checks.dependency_error("mw-demo", other, self.root))
            self.assertTrue(checks.dependency_error("mw-factory", other, self.root))
        self.assertTrue(checks.dependency_error("mw-core", dict(dep, name="window"), self.root))

    def test_unknown_misplaced_and_cross_workspace_members(self):
        package = {"name": "mw-core", "manifest_path": self.root / "crates/mw-core/Cargo.toml",
                   "targets": [], "dependencies": []}
        def errors(workspace=self.root, **changes):
            return list(checks.package_errors(dict(package, **changes), workspace, self.root))
        self.assertFalse(errors())
        self.assertTrue(errors(name="unknown"))
        self.assertTrue(errors(manifest_path=self.root / "other/Cargo.toml"))
        self.assertTrue(errors(workspace=self.root / "network"))
        self.assertTrue(errors(targets=[{"name": "other", "src_path": self.root / "other.rs"}]))

    def test_real_metadata_includes_renamed_target_and_unlisted_manifest(self):
        # 无外部依赖的两个临时工作区，无需下载任何包。
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            (root / "Cargo.toml").write_text('[workspace]\nmembers=["crates/*"]\nresolver="2"\n')
            for name, path in (("mw-core", "crates/mw-core"), ("mw-industry", "crates/mw-industry"),
                               ("mw-network", "network")):
                module = root / path
                (module / "src").mkdir(parents=True)
                (module / "src/lib.rs").touch()
                text = f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2021"\n'
                if name == "mw-network":
                    text += "[workspace]\n"
                if name == "mw-core":
                    text += ('[target."cfg(windows)".dependencies]\n'
                             'alias={package="mw-industry",path="../mw-industry",optional=true}\n')
                (module / "Cargo.toml").write_text(text)
            (root / "extra").mkdir()
            (root / "extra/Cargo.toml").touch()
            errors = list(checks.workspace_errors(root, set(root.rglob("Cargo.toml"))))
            self.assertEqual(len(errors), 2)
            self.assertIn("mw-core 不允许依赖 mw-industry", errors[0])
            self.assertIn("extra", errors[1])


if __name__ == "__main__":
    unittest.main()
