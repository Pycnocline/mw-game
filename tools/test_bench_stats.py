import json
import random
import re
import unittest
from pathlib import Path

import bench_count
import bench_exec
import bench_judge
import bench_stats as stats
import compare_bench

ROOT = Path(__file__).resolve().parent.parent


def rounds(count, scale=1.0, seed=1, ticks=200, spike=5.0):
    """合成多轮样本：每 40 刻一次固有尖峰，叠加只增不减的随机干扰。"""
    rng = random.Random(seed)
    base = [100_000 * (spike if i % 40 == 0 else 1) for i in range(ticks)]
    noise = lambda: 1 + 0.01 * rng.random() + (2 * rng.random() if rng.random() < 0.03 else 0)  # noqa: E731
    return [[int(v * scale * noise()) for v in base] for _ in range(count)]


def series(samples, digest="a", allocs=10.0, n=1):
    out = bench_exec.Series()
    out.meta = {"name": "x", "unit": "u"}
    out.tiers[n] = {"rounds": samples, "setups": [1], "digest": digest, "warmup": 1, "ticks": len(samples[0]),
                    "allocs": allocs, "bytes": allocs * 100}
    return out


class StatsTests(unittest.TestCase):
    def test_nearest_rank_percentile(self):
        values = list(range(1, 101))
        self.assertEqual([stats.percentile(values, q) for q in (500, 990, 999)], [50, 99, 100])
        self.assertEqual(stats.percentile([7], 990), 7)

    def test_denoise_drops_interference_but_keeps_own_spikes(self):
        clean = stats.denoise([[10, 90, 11], [10, 91, 500], [300, 90, 10]])
        self.assertEqual(clean, [10, 90, 10])

    def test_rounds_of_different_length_are_rejected(self):
        with self.assertRaises(ValueError):
            stats.denoise([[1, 2], [1]])

    def test_p999_needs_a_thousand_samples(self):
        self.assertIsNone(stats.summarize(rounds(4))["raw_p999_ns"])
        self.assertIsNotNone(stats.summarize(rounds(5))["raw_p999_ns"])


class JudgeTests(unittest.TestCase):
    def verdicts(self, base, head):
        return {m: r["verdict"] for m, r in stats.judge_time(base, head).items()}

    def test_same_code_is_same(self):
        self.assertEqual(set(self.verdicts(rounds(5), rounds(5, seed=2)).values()), {"same"})

    def test_uniform_slowdown_and_speedup(self):
        slow = self.verdicts(rounds(5), rounds(5, 1.3, seed=2))
        self.assertEqual(set(slow.values()), {"slower"})
        self.assertEqual(set(self.verdicts(rounds(5, 1.3), rounds(5, seed=2)).values()), {"faster"})

    def test_tail_only_regression_shows_in_p99(self):
        found = self.verdicts(rounds(5), rounds(5, seed=2, spike=8.0))
        self.assertEqual((found["p50"], found["p99"]), ("same", "slower"))

    def test_lucky_fast_rounds_are_not_a_regression(self):
        # 同一版本有快慢两种状态，基线碰巧抽中两次快的。
        base = rounds(2, 0.7) + rounds(3, seed=3)
        self.assertEqual(self.verdicts(base, rounds(5, seed=4))["mean"], "maybe-slower")

    def test_tiny_absolute_change_is_ignored(self):
        self.assertEqual(self.verdicts([[100] * 50] * 5, [[900] * 50] * 5)["p99"], "same")

    def test_scattered_interruptions_do_not_hide_p99(self):
        # 每刻 2% 概率被打断，均匀变慢两成仍要在 P99 上抓出。
        def noisy(scale, seed):
            rng = random.Random(seed)
            return [[int(1e5 * scale + (1e6 if rng.random() < 0.02 else 0)) for _ in range(400)] for _ in range(5)]
        found = [self.verdicts(noisy(1, s), noisy(1.2, s + 50))["p99"] for s in range(20)]
        self.assertGreaterEqual(found.count("slower"), 19)

    def test_setup_time_is_judged(self):
        row = stats.judge_setup([90e6, 80e6, 85e6, 99e6], [200e6, 210e6, 190e6, 205e6])
        self.assertEqual(row["verdict"], "slower")
        self.assertEqual(stats.judge_setup([1e6] * 4, [3e6] * 4)["verdict"], "same")

    def test_allocs_are_judged_without_statistics(self):
        self.assertEqual(stats.judge_exact("allocs", 1000, 1005)["verdict"], "same")
        self.assertEqual(stats.judge_exact("allocs", 1000, 1020)["verdict"], "slower")
        self.assertEqual(stats.judge_exact("allocs", 0, 1)["verdict"], "slower")
        self.assertEqual(stats.judge_exact("allocs", 1000, 10)["verdict"], "faster")


class CompareTests(unittest.TestCase):
    def merged(self, *pairs):
        """按 measure_pair 的合并规则处理几批（基线倍率, 当前倍率）。"""
        pool, batches = [], []
        for index, (old, new) in enumerate(pairs):
            batch = [series(rounds(5, old, seed=10 + index)), series(rounds(5, new, seed=20 + index))]
            batches.append(bench_judge.compare_case(*batch))
            if index:
                [kept.extend(more) for kept, more in zip(pool, batch)]
            else:
                pool = [series(list(side.tiers[1]["rounds"])) for side in batch]
        rows = bench_judge.compare_case(*pool)
        bench_judge.merge(rows, batches)
        return rows, batches

    def test_regression_must_repeat(self):
        rows, batches = self.merged((1, 1.3), (1, 1.3))
        self.assertEqual(len(bench_judge.regressions(rows)), 3)
        self.assertFalse(bench_judge.undecided(batches))
        rows, batches = self.merged((1, 1.3), (1, 1))
        self.assertEqual(bench_judge.regressions(rows), [])
        self.assertTrue(bench_judge.undecided(batches))

    def test_small_repeatable_slowdown_is_only_a_warning(self):
        # 代码摆放位置造成的几个百分点每批都能复现，不能让门禁失败，但要写出来。
        rows, batches = self.merged((1, 1.07), (1, 1.07))
        self.assertEqual(batches[0][0]["metrics"]["mean"]["verdict"], "slower")
        self.assertEqual(rows[0]["metrics"]["mean"]["verdict"], "maybe-slower")
        self.assertEqual(bench_judge.regressions(rows), [])

    def test_votes_against_the_pooled_direction_do_not_settle(self):
        rows, batches = self.merged((1, 0.8), (1, 0.8))
        for batch in batches:
            batch[0]["metrics"]["p50"]["verdict"] = "slower"
        bench_judge.merge(rows, batches)
        self.assertEqual(rows[0]["metrics"]["p50"]["verdict"], "maybe-faster")

    def test_unconfirmed_slowdown_is_reported(self):
        rows, batches = self.merged((1, 1.3), (1, 1.3), (1, 1.3))
        for batch in batches[1:]:
            batch[0]["metrics"]["mean"]["verdict"] = "same"
        rows[0]["metrics"]["mean"]["verdict"] = "maybe-slower"
        bench_judge.merge(rows, batches)
        self.assertIn("变慢但不确定", bench_judge.headline(rows))

    def test_one_odd_batch_is_not_reported_when_pooled_is_flat(self):
        rows, batches = self.merged((1, 1.3), (1, 1), (1, 1))
        self.assertEqual(batches[0][0]["metrics"]["mean"]["verdict"], "slower")
        self.assertEqual(rows[0]["metrics"]["mean"]["verdict"], "same")

    def test_alloc_regression_needs_no_repeat(self):
        rows = bench_judge.compare_case(series(rounds(5)), series(rounds(5, seed=2), allocs=20.0))
        self.assertFalse(bench_judge.undecided([rows]))
        self.assertEqual(bench_judge.regressions(rows), ["x n=1 分配次数 ×2.00", "x n=1 分配字节 ×2.00"])

    def recheck(self, head, build, step, count=None):
        """基线对 head 各轮，按给定指令比核对后的档位。"""
        rows = bench_judge.compare_case(series(rounds(5)), series(head, allocs=20.0))
        grow = {"base": {"build": 1000, "step": 1000}, "head": {"build": 1000 * build, "step": 1000 * step}}
        sides = [type("Side", (), {"command": lambda self, case, flags, name=name: name})() for name in grow]
        bench_count.Recheck(count or grow.get)(rows, sides)
        return rows[0]

    def verdict_of(self, *args, metric="mean", **kwargs):
        return self.recheck(*args, **kwargs)["metrics"][metric]["verdict"]

    def test_slowdown_without_more_instructions_is_only_a_warning(self):
        slow = rounds(5, 1.3, seed=2)
        self.assertEqual(self.verdict_of(slow, 1.5, 1.0), "maybe-slower")
        self.assertEqual(self.verdict_of(slow, 1.0, 1.3), "slower")
        self.assertEqual(self.verdict_of(slow, 1.0, 1.0, metric="allocs"), "slower")
        self.assertIn("采样刻 ×1.300", self.recheck(slow, 1.0, 1.3)["note"])

    def test_tail_only_slowdown_is_not_excused_by_the_total(self):
        self.assertEqual(self.verdict_of(rounds(5, seed=2, spike=6.5), 1.0, 1.01, metric="p99"), "slower")

    def test_failed_or_oversized_count_keeps_the_verdict(self):
        def fail(_):
            raise bench_count.subprocess.TimeoutExpired("valgrind", 1)
        slow = rounds(5, 1.3, seed=2)
        self.assertEqual(self.verdict_of(slow, 1, 1, count=fail), "slower")
        huge = [[v * 10**6 for v in one] for one in slow]
        rows = bench_judge.compare_case(series([[v * 10**6 for v in one] for one in rounds(5)]), series(huge))
        bench_count.Recheck(fail)(rows, [])
        self.assertEqual(rows[0]["metrics"]["mean"]["verdict"], "slower")
        self.assertIn("规模太大", rows[0]["note"])

    def test_annotated_table_is_parsed(self):
        table = "2,000 (100.0%)  PROGRAM TOTALS\n1,234 (61.7%)  ???:x::tick::counted_step::<A> [bin]\n"
        self.assertEqual(bench_count.total(table, "counted_step"), 1234)
        with self.assertRaises(ValueError):
            bench_count.total(table, "counted_build")

    def test_random_stalls_leave_a_hint(self):
        stalls = rounds(5, seed=2)
        for index, one in enumerate(stalls):
            for tick in range(index, len(one), 25):
                one[tick] += 3_000_000
        row = bench_judge.compare_case(series(rounds(5)), series(stalls))[0]
        self.assertEqual(row["metrics"]["p99"]["verdict"], "same")
        self.assertIn("位置随机的卡顿", row["note"])

    def test_missing_tier_and_changed_state_are_noted(self):
        rows = bench_judge.compare_case(series(rounds(5)), series(rounds(5), digest="b"))
        self.assertIn("摘要不同", rows[0]["note"])
        rows = bench_judge.compare_case(series(rounds(5)), series(rounds(5), n=2))
        self.assertEqual([r["note"] for r in rows], ["只有一侧有此档"] * 2)
        self.assertIn("只有一侧", bench_judge.render_compare(rows))

    def test_nondeterministic_scene_is_rejected(self):
        doc = {"seed": 1, "tick_ms": 50, "cases": [{"name": "x", "unit": "u", "cap_note": "", "tiers": [
            {"n": 1, "digest": "a", "warmup": 0, "ticks": 1, "setup_ns": 1, "samples_ns": [1]}]}]}
        out = bench_exec.Series()
        out.add(doc)
        doc["cases"][0]["tiers"][0]["digest"] = "b"
        with self.assertRaises(RuntimeError):
            out.add(doc)

    def test_curve_report_renders(self):
        case = bench_judge.curve_case(series(rounds(5)))
        self.assertIn("| x | 1 |", bench_judge.render_curve([case]))


class RepoTests(unittest.TestCase):
    def test_cpu_lists_compare_as_sets(self):
        self.assertEqual(bench_exec.cpu_set("2,0-1"), bench_exec.cpu_set("0-2"))

    def test_unknown_case_is_an_error_and_unbuilt_case_is_skipped(self):
        side = lambda *names: type("Side", (), {"cases": dict.fromkeys(names, 1)})()  # noqa: E731
        base, head = side("a"), side("a", "b")
        self.assertEqual(compare_bench.pick_cases(base, head, None), (["a"], ["b"]))
        self.assertEqual(compare_bench.pick_cases(base, head, ["b"]), ([], ["b"]))
        with self.assertRaises(ValueError):
            compare_bench.pick_cases(base, head, ["c"])

    def test_unmeasured_cases_never_pass(self):
        same = bench_judge.compare_case(series(rounds(5)), series(rounds(5, seed=2)))
        worse = bench_judge.compare_case(series(rounds(5)), series(rounds(5, seed=2), allocs=20.0))
        code = lambda rows, *skipped: compare_bench.exit_code({"rows": rows, "skipped": skipped, "empty": []})  # noqa: E731
        self.assertEqual([code(same), code(same, "b"), code([]), code([], "b")], [0, 4, 4, 4])
        self.assertEqual([code(worse), code(worse, "b")], [1, 1])
        self.assertEqual(compare_bench.exit_code({"rows": same, "skipped": [], "empty": ["b"]}), 4)

    def test_tick_copies_are_identical(self):
        texts = {(ROOT / s / "scale_curve" / "tick.rs").read_text(encoding="utf-8") for *_, s in bench_exec.SUITES}
        self.assertEqual(len(texts), 1)

    def test_baseline_names_a_full_commit(self):
        doc = json.loads((ROOT / "tools/perf-baseline.json").read_text(encoding="utf-8"))
        self.assertEqual(doc["format"], "mw-game/perf-baseline/v1")
        self.assertTrue(re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", doc["commit"]))


if __name__ == "__main__":
    unittest.main()
