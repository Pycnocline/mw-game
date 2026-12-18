import io
import json
from pathlib import Path
import tempfile
import unittest

import shard_progress as sp


def run(argv, content):
    out = io.StringIO()
    code = sp.main(argv, content=content, out=out)
    return code, out.getvalue()


class ShardProgressTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.content = Path(self.tmp.name)
        plan = {"bio-a": ["base:a", "base:b"], "bio-b": ["base:c"], "magic-x": ["base:m"]}
        (self.content / "shard-plan.json").write_text(json.dumps(plan), encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def shard(self, group, ids):
        d = self.content / "shards" / group
        d.mkdir(parents=True)
        entries = [{"id": i, "kind": "item"} for i in ids]
        (d / "shard.json").write_text(json.dumps({"group": group, "entries": entries}), encoding="utf-8")

    def test_empty_is_zero_and_totals_match_plan(self):
        code, text = run(["--json"], self.content)
        rows = json.loads(text)
        self.assertEqual(code, 0)
        self.assertEqual(sum(r["planned"] for r in rows.values()), 4)
        self.assertEqual(sum(r["covered"] for r in rows.values()), 0)

    def test_complete_shard_raises_percentage(self):
        self.shard("bio-a", ["base:a", "base:b"])
        rows = json.loads(run(["--json"], self.content)[1])
        self.assertEqual((rows["bio"]["covered"], rows["bio"]["planned"], rows["bio"]["done"]), (2, 3, 1))
        code, text = run(["--group", "bio-a"], self.content)
        self.assertEqual(code, 0)
        self.assertIn("缺 0，多 0", text)

    def test_extra_id_fails_with_exit_code_one(self):
        self.shard("bio-b", ["base:c", "base:oops"])
        code, text = run(["--group", "bio-b", "--json"], self.content)
        self.assertEqual(code, 1)
        self.assertEqual(json.loads(text)["extra"], ["base:oops"])

    def test_missing_ids_are_listed(self):
        self.shard("bio-a", ["base:a"])
        code, text = run(["--group", "bio-a"], self.content)
        self.assertEqual(code, 1)
        self.assertIn("缺 base:b", text)

    def test_unknown_group(self):
        self.assertEqual(run(["--group", "nope"], self.content)[0], 2)

    def test_text_table_has_total_line(self):
        self.assertIn("合计", run([], self.content)[1])


if __name__ == "__main__":
    unittest.main()
