"""check_doc_links 的单元测试：只覆盖链接解析，不依赖仓库内容。"""

import unittest

import check_doc_links as links


class MarkdownTargets(unittest.TestCase):
    def test_inline_and_reference_links(self):
        text = "见[甲](a/b.md#x)与[乙](<c.md> \"标题\")\n\n[ref]: ../d.md\n"
        got = [t for _, t in links.markdown_targets(text)]
        self.assertEqual(got, ["a/b.md#x", "c.md", "../d.md"])

    def test_fenced_code_is_skipped(self):
        text = "```\n[甲](missing.md)\n```\n[乙](real.md)\n"
        got = [t for _, t in links.markdown_targets(text)]
        self.assertEqual(got, ["real.md"])

    def test_plain_doc_path_pattern(self):
        m = links.DOC_PATH.search("见 docs/guides/wiring.md。")
        self.assertEqual(m.group(1), "docs/guides/wiring.md")
        self.assertIsNone(links.DOC_PATH.search("xdocs/a.md"))


if __name__ == "__main__":
    unittest.main()
