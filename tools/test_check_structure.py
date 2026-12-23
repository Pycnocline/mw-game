from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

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

    def test_client_build_directory_exclusion_is_scoped(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for prefix in ("client", "client/src"):
                output = root / prefix / "target"
                output.mkdir(parents=True)
                (output / "file.rs").touch()
            self.assertEqual(list(checks.entries(root)), [root / "client/src/target/file.rs"])


class PackageTests(unittest.TestCase):
    root = Path.cwd().resolve()

    def test_registered_crate_boundaries(self):
        for owner, (directory, allowed) in checks.PACKAGES.items():
            if not directory.startswith("crates/"):
                continue
            with self.subTest(owner=owner):
                self.assertEqual(directory, f"crates/{owner}")
                for dep in allowed | checks.TEST_ONLY.get(owner, set()):
                    edge = {"name": dep, "kind": None}
                    if dep in checks.PACKAGES:
                        edge["path"] = self.root / checks.PACKAGES[dep][0]
                    else:
                        edge["source"] = "registry+index"
                    check = checks.dependency_error
                    self.assertEqual(check(owner, edge, self.root) is None, dep in allowed)
                    test = dict(edge, kind="dev")
                    self.assertEqual(check(owner, test, self.root) is None,
                                     dep in checks.TEST_ONLY.get(owner, set()))
                    self.assertTrue(check(owner, dict(edge, kind="build"), self.root))
                client = {"name": "mw-scene", "kind": None, "path": self.root / "client"}
                self.assertTrue(checks.dependency_error(owner, client, self.root))

    def test_steward_and_chronicle_dependencies(self):
        expected = {"mw-steward": {"serde", "serde_json"}, "mw-chronicle": {"mw-coord", "serde"}}
        for name, deps in expected.items():
            with self.subTest(name=name):
                self.assertEqual(checks.PACKAGES[name][0], f"crates/{name}")
                self.assertEqual(checks.PACKAGES[name][1], deps)
                edge = {"name": "mw-world", "kind": None, "path": self.root / "crates/mw-world"}
                self.assertTrue(checks.dependency_error(name, edge, self.root))

    def test_docs_lint_allowance(self):
        allow = "#![allow(missing_docs)]\n"
        self.assertEqual(checks.docs_lint_errors("mw-genome", allow), [])
        self.assertEqual(checks.docs_lint_errors("mw-genome", "#![warn(missing_docs)]\n"), [])
        self.assertTrue(checks.docs_lint_errors("mw-genome", "//! x\n"))
        self.assertTrue(checks.docs_lint_errors("mw-new-crate", allow))
        self.assertEqual(checks.docs_lint_errors("mw-new-crate", "#![warn(missing_docs)]\n"), [])
        self.assertEqual(checks.docs_lint_errors("mw-new-crate", "//! x\n"), [])

    def test_genome_dependencies(self):
        self.assertEqual(checks.PACKAGES["mw-genome"][1], {"serde", "serde_json"})
        self.assertEqual(checks.TEST_ONLY.get("mw-genome", set()), set())

    def test_factories_compare_against_reference_only_in_tests(self):
        dep = {"name": "mw-industry", "path": self.root / "crates/mw-industry", "kind": "dev"}
        self.assertIsNone(checks.dependency_error("mw-machine", dep, self.root))
        for kind in (None, "build"):
            self.assertTrue(checks.dependency_error("mw-machine", dict(dep, kind=kind), self.root))

    def test_crops_dependencies(self):
        self.assertEqual(checks.PACKAGES["mw-crops"][1], {"mw-coord", "mw-genome", "serde", "serde_json"})
        self.assertEqual(checks.TEST_ONLY.get("mw-crops", set()), set())

    def test_renaming_optional_platform_dependency_does_not_change_direction(self):
        dep = {"name": "mw-demo", "kind": None, "rename": "mw-core",
               "optional": True, "target": "cfg(windows)", "path": self.root / "apps/mw-demo"}
        for package in ("mw-core", "mw-machine", "mw-industry", "mw-network"):
            self.assertTrue(checks.dependency_error(package, dep, self.root))

    def test_husbandry_dependencies(self):
        self.assertEqual(checks.PACKAGES["mw-husbandry"][1], {"mw-genome", "serde", "serde_json"})
        self.assertEqual(checks.TEST_ONLY.get("mw-husbandry", set()), set())

    def test_reject_unregistered_external_and_spoofed_local_dependencies(self):
        dep = {"name": "mw-core", "kind": None, "path": self.root / "crates/mw-core"}
        self.assertIsNone(checks.dependency_error("mw-industry", dep, self.root))
        for name in ("mw-core", "serde", "window"):
            other = {"name": name, "kind": None, "path": self.root / "apps/mw-demo"}
            self.assertTrue(checks.dependency_error("mw-demo", other, self.root))
            self.assertTrue(checks.dependency_error("mw-machine", other, self.root))
        self.assertTrue(checks.dependency_error("mw-core", dict(dep, name="window"), self.root))

    def test_diet_dependencies(self):
        self.assertEqual(checks.PACKAGES["mw-diet"][1], {"serde", "serde_json"})
        self.assertEqual(checks.TEST_ONLY.get("mw-diet", set()), set())

    def test_graphics_api_is_private_to_the_backend(self):
        for name in ("wgpu", "egui-wgpu"):
            dep = {"name": name, "rename": "glam", "kind": None, "source": "registry+index",
                   "optional": True, "target": "cfg(windows)"}
            for owner in checks.PACKAGES:
                error = checks.dependency_error(owner, dep, self.root)
                # 渲染实验是 wgpu 后端的可拆插件，只允许直接用 wgpu。
                owners = {"mw-graphics"} | ({"mw-horizon", "mw-blastfx", "mw-lab-neural", "mw-lab-occlusion", "mw-radiance"} if name == "wgpu" else set())
                self.assertEqual(error is None, owner in owners, (owner, name))
        backend = {"name": "mw-graphics", "kind": None, "path": self.root / "client/graphics"}
        self.assertIsNone(checks.dependency_error("mw-desktop", backend, self.root))
        self.assertTrue(checks.dependency_error("mw-scene", backend, self.root))
        self.assertTrue(checks.dependency_error("mw-graphics", dict(dep, name="winit"), self.root))

    def test_culture_dependencies(self):
        self.assertEqual(checks.PACKAGES["mw-culture"][1], {"mw-genome", "serde", "serde_json"})
        self.assertEqual(checks.TEST_ONLY.get("mw-culture", set()), set())

    def test_locked_runtime_leak_via_a_specific_helper_version(self):
        for owner in ("mw-scene", "mw-machine", "mw-core"):
            root = {"name": owner, "version": "1", "dependencies": ["helper 1"]}
            packages = [
                root,
                {"name": "helper", "version": "1"},
                {"name": "helper", "version": "2", "dependencies": ["wgpu", "bevy_tasks"]},
                {"name": "mw-graphics", "version": "1", "dependencies": ["wgpu"]},
                {"name": "mw-desktop", "version": "1", "dependencies": ["mw-graphics"]},
            ]
            self.assertFalse(list(checks.locked_errors(packages)))
            root["dependencies"] = ["helper 2"]
            self.assertEqual(len(list(checks.locked_errors(packages))), 2)

    def test_pathfind_dependencies(self):
        self.assertEqual(checks.PACKAGES["mw-pathfind"][1], {"mw-coord"})
        self.assertEqual(checks.TEST_ONLY.get("mw-pathfind", set()), {"mw-logistics"})

    def test_scene_cannot_borrow_a_nested_package_entry(self):
        client = self.root / "client"
        package = {"name": "mw-scene", "manifest_path": client / "Cargo.toml", "dependencies": [],
                   "targets": [{"name": "lib", "src_path": client / "graphics/src/lib.rs"}]}
        self.assertTrue(list(checks.package_errors(package, client, self.root)))
        package["targets"][0]["src_path"] = client / "src/lib.rs"
        self.assertFalse(list(checks.package_errors(package, client, self.root)))
        self.assertTrue(list(checks.package_errors(package, self.root, self.root)))

    def test_migrate_dependencies(self):
        self.assertEqual(checks.PACKAGES["mw-migrate"][1], {"mw-save"})
        self.assertEqual(checks.TEST_ONLY.get("mw-migrate", set()), {"mw-world"})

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
        # 无外部依赖的三个临时工作区，无需下载任何包。
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            (root / "Cargo.toml").write_text('[workspace]\nmembers=["crates/*"]\nresolver="2"\n')
            for name, path in (("mw-core", "crates/mw-core"), ("mw-industry", "crates/mw-industry"),
                               ("mw-network", "network"), ("mw-scene", "client"),
                               ("mw-desktop", "client/desktop"), ("mw-graphics", "client/graphics")):
                module = root / path
                (module / "src").mkdir(parents=True)
                (module / "src/lib.rs").touch()
                text = f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2021"\n'
                if name == "mw-network":
                    text += "[workspace]\n"
                if name == "mw-scene":
                    text += '[workspace]\nmembers=["desktop","graphics"]\n'
                if name == "mw-core":
                    text += ('[target."cfg(windows)".dependencies]\n'
                             'alias={package="mw-industry",path="../mw-industry",optional=true}\n')
                (module / "Cargo.toml").write_text(text)
            (root / "extra").mkdir()
            (root / "extra/Cargo.toml").touch()
            # 离线检查不能在客户端目录触发专用工具链的自动下载。
            with patch.object(checks.subprocess, "check_output", wraps=checks.subprocess.check_output) as cargo:
                errors = list(checks.workspace_errors(root, set(root.rglob("Cargo.toml"))))
            self.assertEqual([call.kwargs["cwd"] for call in cargo.call_args_list], [root] * 3)
            self.assertEqual(len(errors), 2)
            self.assertIn("mw-core 不允许依赖 mw-industry", errors[0])
            self.assertIn("extra", errors[1])


class FoundationTests(unittest.TestCase):
    def source(self, code, path="crates/mw-power/src/lib.rs"):
        return list(checks.source_errors(Path(path), code.encode()))

    def test_clocks_and_threads(self):
        for call in ("std::thread::spawn", "std::time::Instant::now", "SystemTime::now",
                     "thread :: /* run */ spawn", "Instant ::\n now"):
            self.assertTrue(self.source(f"fn f() {{ {call}(); }}"), call)
        self.assertFalse(self.source("fn f(now_ms: u64) -> u64 { now_ms }"))

    def test_exact_test_scopes(self):
        body = 'fn f() { if true { let _ = "}"; } Instant::now(); }'
        for attr in ("#[test]", "#[cfg(test)]", "#![cfg(test)]"):
            self.assertFalse(self.source(f"{attr} {body}"))
        code = f"#[cfg(test)] mod cases {{ {body} }}"
        self.assertFalse(self.source(code))
        self.assertEqual(len(self.source(code + body)), 1)
        for attr in ("#[cfg(not(test))]", "#[cfg(any(test, unix))]", "#[cfg(test)] mod t;"):
            self.assertTrue(self.source(f"{attr} {body}"))
        self.assertTrue(self.source(body, "crates/mw-power/src/tests.rs"))
        self.assertFalse(self.source(body, "crates/mw-power/tests/nested/case.rs"))

    def test_non_code_and_timing_tools(self):
        self.assertFalse(self.source('/* /* */ Instant::now() */ // std::thread::spawn'))
        self.assertFalse(self.source('let s = r#" " SystemTime::now() "#;'))
        for name in ("mw-telemetry", "mw-bench", "mw-runtime"):
            self.assertFalse(self.source("Instant::now();", f"crates/{name}/src/lib.rs"))

    def test_timing_exemption_does_not_allow_worker_creation(self):
        for name in ("mw-telemetry", "mw-bench"):
            path = f"crates/{name}/src/lib.rs"
            self.assertFalse(self.source("std::time::SystemTime::now();", path))
            self.assertTrue(self.source("std::thread::spawn(|| {});", path))

    def graph(self, **edges):
        packages = [{"name": name.replace("_", "-"), "version": "1", "dependencies": deps}
                    for name, deps in edges.items()]
        return list(checks.locked_errors(packages))

    def test_no_reverse_edges_even_via_external_helpers(self):
        for target in ("mw-runtime", "mw-mod-power"):
            self.assertTrue(self.graph(mw_power=[target]))
            self.assertTrue(self.graph(mw_power=["helper"], helper=[target]))
        self.assertFalse(self.graph(mw_power_opt=["mw-power"]))

    def test_no_sibling_adapters(self):
        self.assertFalse(self.graph(mw_mod_a=["mw-runtime", "mw-power", "mw-power-opt"]))
        self.assertTrue(self.graph(mw_mod_a=["mw-mod-b"]))
        self.assertTrue(self.graph(mw_mod_a=["helper"], helper=["mw-mod-b"]))
        self.assertTrue(self.graph(mw_mod_a=["mw-save"]))

    def test_runtime_reaches_world_only_through_storage(self):
        self.assertFalse(self.graph(mw_runtime=["mw-save", "mw-migrate", "mw-telemetry"],
                                    mw_save=["mw-world", "mw-worldgen"],
                                    mw_migrate=["mw-save", "mw-world"]))
        self.assertTrue(self.graph(mw_runtime=["mw-world"]))
        self.assertTrue(self.graph(mw_runtime=["mw-save"], mw_save=["mw-power"]))
        self.assertTrue(self.graph(mw_runtime=["helper", "mw-save"], mw_save=["mw-world"],
                                   helper=["mw-world"]))

    def test_no_graphics_or_async_in_runtime(self):
        for dep in ("winit", "wgpu", "bevy_ecs", "tokio", "async-std", "smol"):
            self.assertTrue(self.graph(mw_runtime=["helper"], helper=[dep]), dep)

    def test_allowlist_does_not_override_layers(self):
        root = Path.cwd().resolve()
        packages = {"mw-mod-a": ("crates/mw-mod-a", {"mw-mod-b", "mw-power", "serde"}),
                    "mw-mod-b": ("crates/mw-mod-b", set())}
        with patch.dict(checks.PACKAGES, packages):
            def check(name, **dep):
                return checks.dependency_error("mw-mod-a", dict(name=name, kind=None, **dep), root)
            self.assertIsNone(check("mw-power", path=root / "crates/mw-power"))
            self.assertTrue(check("mw-mod-b", path=root / "crates/mw-mod-b", rename="helper"))
            self.assertIsNone(check("serde", source="registry+index"))
            self.assertTrue(check("serde_json", source="registry+index"))


if __name__ == "__main__":
    unittest.main()
