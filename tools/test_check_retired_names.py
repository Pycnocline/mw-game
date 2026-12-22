"""tools/check_retired_names.py 的匹配规则。"""

import tempfile
import unittest
from pathlib import Path

import check_retired_names as retired

TABLE = retired.load("# 注释\nmeat_raw raw_meat\nitem_ore_chunk_* ore_chunk_*\nbase:charge base:tnt\n")


class RetiredNames(unittest.TestCase):
    def hits(self, name, text):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / name).write_text(text, encoding="utf-8")
            return [(line, old, new) for _, line, old, new in retired.scan(Path(tmp), [name], TABLE)]

    def test_whole_words_only(self):
        self.assertEqual(self.hits("a.rs", "meat_rawness charge base:charged\n"), [])
        self.assertEqual(self.hits("a.rs", "x\n\"base:meat_raw\"\n"), [(2, "meat_raw", "raw_meat")])
        self.assertEqual(self.hits("a.rs", "base:charge"), [(1, "base:charge", "base:tnt")])

    def test_prefix_entries_catch_built_names(self):
        self.assertEqual(self.hits("a.rs", "format!(\"base:item_ore_chunk_{m}\")"),
                         [(1, "item_ore_chunk_", "ore_chunk_…")])

    def test_file_names_count(self):
        self.assertEqual(self.hits("meat_raw.png", ""), [(0, "meat_raw", "raw_meat")])


if __name__ == "__main__":
    unittest.main()
