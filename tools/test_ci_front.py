"""ci_front 的分档和挑选规则。"""

import unittest
from datetime import datetime, timezone

from ci_front import CONTENT, FIX, SPEED, URGENT, looks_mixed, may_yield, stranded, tier, untouched, waiting_since

NOW = datetime(2030, 1, 1, 12, 0, tzinfo=timezone.utc)


def run(**changes):
    base = {"event": "pull_request", "head_sha": "a", "created_at": "2030-01-01T11:30:00Z", "run_attempt": 1}
    return base | changes


def job(status, created="2030-01-01T11:30:00Z"):
    return {"status": status, "created_at": created}


class TierTest(unittest.TestCase):
    def test_title(self):
        for title in ("fix: 甲", "fix(logistics): 甲", "修好光影", "修复联机", "Revert \"甲\""):
            self.assertEqual(tier(title, []), FIX, title)
        for title in ("feat: 甲", "厂房：能运转的电池厂", "fixture 整理"):
            self.assertEqual(tier(title, []), CONTENT, title)

    def test_label_wins(self):
        self.assertEqual(tier("feat: 甲", ["ci:urgent"]), URGENT)
        self.assertEqual(tier("fix: 甲", ["ci:content"]), CONTENT)
        self.assertEqual(tier("甲", ["ci:content", "ci:fix", "bug"]), FIX)
        self.assertEqual(tier("chore: 甲", ["ci:speed"]), SPEED)
        self.assertTrue(URGENT < SPEED < FIX < CONTENT)


    def test_mixed_warning(self):
        self.assertTrue(looks_mixed("厂房：一键搭整座厂房", 2113))
        self.assertFalse(looks_mixed("fix: 甲", 2113))
        self.assertFalse(looks_mixed("水底黑线没了", 40))


class YieldTest(unittest.TestCase):
    def test_only_lower_tier_pr_runs(self):
        self.assertTrue(may_yield(run(), FIX, {"a": CONTENT}, NOW))
        self.assertTrue(may_yield(run(), URGENT, {"a": FIX}, NOW))
        self.assertFalse(may_yield(run(), FIX, {"a": FIX}, NOW))
        self.assertFalse(may_yield(run(event="push"), FIX, {"a": CONTENT}, NOW))
        self.assertFalse(may_yield(run(head_sha="old"), FIX, {"a": CONTENT}, NOW))

    def test_no_starving(self):
        heads = {"a": CONTENT}
        self.assertFalse(may_yield(run(created_at="2030-01-01T11:00:00Z"), FIX, heads, NOW))
        self.assertFalse(may_yield(run(run_attempt=3), FIX, heads, NOW))

    def test_retired_workflows_stay_cancelled(self):
        gone = {"id": 1, "workflow_id": 1, "status": "completed", "conclusion": "cancelled",
                "path": "workflows/client-check.yml"}
        self.assertEqual(stranded([gone]), [])

    def test_stranded(self):
        def state(number, workflow, conclusion, status="completed"):
            return {"id": number, "workflow_id": workflow, "status": status, "conclusion": conclusion}

        runs = [state(1, "甲", "cancelled"), state(2, "甲", "success"), state(3, "乙", "cancelled"),
                state(4, "丙", None, "queued")]
        self.assertEqual([r["id"] for r in stranded(runs)], [3])

    def test_jobs(self):
        self.assertTrue(untouched([job("queued")]))
        self.assertFalse(untouched([job("queued"), job("in_progress")]))
        self.assertFalse(untouched([]))
        self.assertIsNone(waiting_since([job("completed")]))
        self.assertEqual(waiting_since([job("queued"), job("queued", "2030-01-01T11:00:00Z")]).hour, 11)


if __name__ == "__main__":
    unittest.main()
