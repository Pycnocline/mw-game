"""Unit tests for tools/check_i18n.py."""

from pathlib import Path
import tempfile
import unittest

import check_i18n


class CheckI18nTest(unittest.TestCase):
    def test_detects_cjk_string_and_raw_string_literals(self) -> None:
        src = 'fn f() { let a = "你好"; let b = r#"世界"#; }\n'
        errs = check_i18n.scan_rust_cjk_literals(src, "sample.rs")
        self.assertEqual(len(errs), 2)
        self.assertIn("你好", errs[0])
        self.assertIn("世界", errs[1])

    def test_skips_comments_char_literals_and_cfg_test(self) -> None:
        src = """
// 中文注释
/* 多行
   中文注释 */
fn ok() {
    let ch = '中';
    let s = "hello";
    let r = r#"world"#;
}

#[cfg(test)]
mod tests {
    #[test]
    fn sample() {
        let label = "断言中文";
        assert_eq!(label, "断言中文");
    }
}
"""
        errs = check_i18n.scan_rust_cjk_literals(src, "ok.rs")
        self.assertEqual(errs, [])

    def test_handles_escaped_quotes_and_lifetimes(self) -> None:
        src = "fn f<'a>(x: &'a str) -> &'static str { let _ = \"a\\\"b\"; \"ok\" }\n"
        self.assertEqual(check_i18n.scan_rust_cjk_literals(src, "life.rs"), [])

    def test_pack_parser_checks_syntax_duplicates_and_escapes(self) -> None:
        bad = "ui.a = ok\nui.a = dup\nbad line\nUI.Bad = x\nui.esc = \\q\nui.end = \\\n"
        entries, errs = check_i18n.parse_lang_text(bad, "bad.txt")
        self.assertEqual(entries, {"ui.a": "ok"})
        self.assertEqual(len(errs), 5)

    def test_pack_parity_reports_missing_keys(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lang = root / check_i18n.PACK_DIR
            lang.mkdir(parents=True)
            (lang / "zh_cn.txt").write_text("ui.a = 甲\nui.b = 乙\n", encoding="utf-8")
            (lang / "en_us.txt").write_text("ui.a = A\nui.c = C\n", encoding="utf-8")
            errs = check_i18n.check_packs(root)
            self.assertEqual(len(errs), 2)
            self.assertTrue(any("ui.b" in e for e in errs))
            self.assertTrue(any("ui.c" in e for e in errs))

    def test_items_coverage_and_player_visible_files(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            lang = root / check_i18n.PACK_DIR
            lang.mkdir(parents=True)
            (lang / "zh_cn.txt").write_text("item.log = 原木\n", encoding="utf-8")
            (lang / "en_us.txt").write_text("item.log = Log\n", encoding="utf-8")
            items = root / check_i18n.ITEMS_DIR / "basics.json"
            items.parent.mkdir(parents=True)
            items.write_text('{"items":[{"key":"log"},{"key":"stone"}]}', encoding="utf-8")
            errs = check_i18n.check_items_coverage(root)
            self.assertEqual(len(errs), 2)
            self.assertTrue(all("item.stone" in e for e in errs))

            sample = root / "sample.rs"
            sample.write_text('fn notice() -> &\'static str { "中文提示" }\n', encoding="utf-8")
            file_errs = check_i18n.check_sources(root, (), ("sample.rs",))
            self.assertEqual(len(file_errs), 1)
            self.assertIn("中文提示", file_errs[0])


if __name__ == "__main__":
    unittest.main()
