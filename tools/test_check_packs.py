"""check_packs.py 离线解析与冲突校验单元测试。"""

from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_packs  # noqa: E402


def write_mod(root, slug, body, version="0.2.0", extra_rs=None):
    cdir = root / "crates" / f"mw-mod-{slug}" / "src"
    cdir.mkdir(parents=True, exist_ok=True)
    (cdir.parent / "Cargo.toml").write_text(
        f'[package]\nname = "mw-mod-{slug}"\nversion = "{version}"\n',
        encoding="utf-8",
    )
    (cdir / "lib.rs").write_text(body, encoding="utf-8")
    if extra_rs:
        for rel, content in extra_rs.items():
            target = cdir / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(content, encoding="utf-8")


def manifest_rs(pid, version="0, 2, 0", deps="&[]", conflicts="&[]", ns=None, doms=None, consts=""):
    ns_s = f'&["{pid}"]' if ns is None else ns
    dom_s = f'&["base:{pid}"]' if doms is None else doms
    return (
        f"{consts}\n"
        "pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {\n"
        f'    id: "{pid}",\n'
        f"    version: mw_runtime::SemVer::new({version}),\n"
        "    engine_min: mw_runtime::SemVer::new(0, 2, 0),\n"
        f"    deps: {deps},\n"
        f"    conflicts: {conflicts},\n"
        f"    namespaces: {ns_s},\n"
        f"    domains: {dom_s},\n"
        "};\n"
    )


class CheckPacksTest(unittest.TestCase):
    def make_root(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        (root / "Cargo.toml").write_text('[workspace.package]\nversion = "0.2.0"\n', encoding="utf-8")
        return root

    def test_valid_workspace_and_submodule_const_resolution(self):
        root = self.make_root()
        write_mod(
            root,
            "alpha",
            "mod manifest;\npub use manifest::MANIFEST;\npub const ALPHA_ID: &str = \"base:alpha\";\n",
            extra_rs={"manifest.rs": manifest_rs("alpha", doms="&[ALPHA_ID]")},
        )
        write_mod(
            root,
            "beta",
            manifest_rs(
                "beta",
                deps='&[mw_runtime::PackDep { id: "alpha", min_version: mw_runtime::SemVer::new(0, 2, 0) }]',
            ),
        )
        count, errors = check_packs.check_root(root)
        self.assertEqual(count, 2)
        self.assertEqual(errors, [])

    def test_rejects_domain_and_namespace_conflicts(self):
        root = self.make_root()
        write_mod(root, "alpha", manifest_rs("alpha", ns='&["shared"]', doms='&["base:dup"]'))
        write_mod(root, "beta", manifest_rs("beta", ns='&["shared"]', doms='&["base:dup"]'))
        _, errors = check_packs.check_root(root)
        self.assertTrue(any("命名空间冲突" in e for e in errors), errors)
        self.assertTrue(any("存档域冲突" in e for e in errors), errors)

    def test_rejects_self_conflict_mutual_conflict_and_cycle(self):
        root = self.make_root()
        write_mod(
            root,
            "alpha",
            manifest_rs(
                "alpha",
                deps='&[mw_runtime::PackDep { id: "beta", min_version: mw_runtime::SemVer::new(0, 2, 0) }]',
                conflicts='&["alpha", "beta"]',
            ),
        )
        write_mod(
            root,
            "beta",
            manifest_rs(
                "beta",
                deps='&[mw_runtime::PackDep { id: "alpha", min_version: mw_runtime::SemVer::new(0, 2, 0) }]',
            ),
        )
        _, errors = check_packs.check_root(root)
        self.assertTrue(any("自互斥" in e for e in errors), errors)
        self.assertTrue(any("互斥冲突" in e for e in errors), errors)
        self.assertTrue(any("依赖存在环" in e for e in errors), errors)

    def test_rejects_crate_name_and_version_mismatch(self):
        root = self.make_root()
        write_mod(root, "alpha", manifest_rs("wrong_id", version="0, 3, 0"), version="0.2.0")
        _, errors = check_packs.check_root(root)
        self.assertTrue(any("不对齐" in e for e in errors), errors)
        self.assertTrue(any("版本" in e for e in errors), errors)

    def test_rejects_missing_manifest_and_invalid_id(self):
        root = self.make_root()
        write_mod(root, "alpha", "pub fn noop() {}\n")
        _, errors = check_packs.check_root(root)
        self.assertTrue(any("恰好声明一个" in e for e in errors), errors)

        root2 = self.make_root()
        write_mod(root2, "alpha", manifest_rs("Bad-Id"))
        _, errors2 = check_packs.check_root(root2)
        self.assertTrue(any("非法包标识" in e for e in errors2), errors2)


if __name__ == "__main__":
    unittest.main()
