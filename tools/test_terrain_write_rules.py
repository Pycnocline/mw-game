"""`terrain_write_rules` 静态回归防线单元测试。"""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import terrain_write_rules as rules


class TerrainWriteRulesTests(unittest.TestCase):
    def test_rejects_new_bypass_in_migrated_files(self):
        for rel in (
            "client/play/src/packs/farm.rs",
            "client/play/src/packs/farm_ops.rs",
            "client/play/src/bucket_use.rs",
            "client/play/src/container_edits.rs",
        ):
            src = b"fn f(world: &mut World, p: BlockPos, b: BlockId) { world.set_block(p, b); }"
            errors = list(rules.source_errors(Path(rel), src))
            self.assertEqual(len(errors), 1, rel)
            self.assertIn("0", errors[0])

    def test_rejects_extra_call_beyond_allowlist(self):
        rel = Path("client/play/src/game_edit.rs")
        ok = b"fn f(g: &mut G, p: P, b: B) { g.set_block(p, b); }"
        bad = b"fn f(g: &mut G, p: P, b: B) { g.set_block(p, b); g.set_block(p, b); }"
        self.assertEqual(list(rules.source_errors(rel, ok)), [])
        self.assertEqual(len(list(rules.source_errors(rel, bad))), 1)

    def test_skips_comments_strings_and_cfg_test(self):
        rel = Path("client/play/src/packs/farm.rs")
        src = (
            b"// world.set_block(p, b);\n"
            b'fn note() -> &\'static str { "world.set_block(p, b)" }\n'
            b"#[cfg(test)]\n"
            b"mod tests { fn t() { world.set_block(p, b); world.set_block_with(p, b, r); } }\n"
            b"#[test]\n"
            b"fn t2() { world.set_block(p, b); }\n"
        )
        self.assertEqual(list(rules.source_errors(rel, src)), [])

    def test_skips_test_files_and_other_crates(self):
        src = b"fn t() { world.set_block(p, b); }"
        self.assertEqual(
            list(rules.source_errors(Path("client/play/src/foo_tests.rs"), src)),
            [],
        )
        self.assertEqual(
            list(rules.source_errors(Path("client/play/src/packs/tests/helper.rs"), src)),
            [],
        )
        self.assertEqual(
            list(rules.source_errors(Path("crates/mw-world/src/world.rs"), src)),
            [],
        )

    def test_migrated_files_are_not_allowlisted(self):
        for rel in (
            "client/play/src/packs/farm.rs",
            "client/play/src/packs/farm_ops.rs",
            "client/play/src/bucket_use.rs",
            "client/play/src/container_edits.rs",
        ):
            self.assertNotIn(rel, rules.ALLOWED_DIRECT_WRITES)

    def test_ignores_terrain_domain_commit_helpers(self):
        rel = Path("client/play/src/packs/farm.rs")
        src = b"fn f(ctx: &mut Ctx, p: P, b: B) { ctx.commit_block(p, b); ctx.commit_blocks(&[(p, b)]); }"
        self.assertEqual(list(rules.source_errors(rel, src)), [])


if __name__ == "__main__":
    unittest.main()
