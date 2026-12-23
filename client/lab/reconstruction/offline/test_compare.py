"""用内存中的合成报告核对八景配对与拒收条件。"""

import itertools
import json
import unittest

if __package__:
    from .compare import FRAMES, PATHS, SCENES, compare, draws, interval, parse
else:
    from compare import FRAMES, PATHS, SCENES, compare, draws, interval, parse


def sample():
    """常量得分的逐段均值和总体均值都等于自身。"""
    scores = {
        "model": dict(psnr_db=36, ssim=0.875, temporal_mae=0.125),
        "own": dict(psnr_db=35, ssim=0.75, temporal_mae=0.25),
        "general": dict(psnr_db=34, ssim=0.8125, temporal_mae=0.5),
    }
    rows = []
    for scene in SCENES:
        for path in PATHS:
            frames = {
                m: [dict(v, temporal_mae=None)] + [v] * (FRAMES - 1)
                for m, v in scores.items()
            }
            rows.append(dict(clip=f"{scene}-1-{path}", path=path, frames=FRAMES,
                             scores=scores, per_frame=frames))
    means = {key: scores for key in (*PATHS, "all")}
    # 经真实解析入口拆开重复引用，随后可以单独修改一帧。
    return parse(json.dumps(dict(split="vista", sequences=rows, mean=means)))


class Comparison(unittest.TestCase):
    """逐项胜负、按景重采样与不完整输入。"""

    def test_win_and_tie(self):
        data = sample()
        result = compare(data)
        self.assertTrue(result["all_pass"])
        gain = result["groups"]["all"]["gain"]["best"]
        self.assertEqual(gain["psnr_db"]["ci95"], [1, 1])
        self.assertEqual(gain["ssim"]["mean_gain"], 0.0625)
        self.assertEqual(gain["temporal_mae"]["mean_gain"], 0.125)

        first = data["sequences"][0]
        for frame in first["per_frame"]["model"][1:]:
            frame["temporal_mae"] = 0.25
        first["scores"]["model"]["temporal_mae"] = 0.25
        for key, n in (("all", 16), ("still", 8)):
            data["mean"][key]["model"]["temporal_mae"] += 0.125 / n
        result = compare(data)
        self.assertFalse(result["all_pass"])
        self.assertEqual(result["wins_all_metrics"], 15)
        self.assertEqual(result["worst"]["temporal_mae"]["clip"], first["clip"])

    def test_paired_by_scene(self):
        # 同景两路的变化完全抵消，逐段独立抽样会产生错误的非零区间宽度。
        data = sample()
        for i, row in enumerate(data["sequences"]):
            change = (1 if i < 8 else -1) * (1 if i % 2 else -1)
            row["scores"]["model"]["psnr_db"] += change
            for frame in row["per_frame"]["model"]:
                frame["psnr_db"] += change
        data["sequences"].reverse()
        groups = compare(data)["groups"]
        self.assertEqual(groups["all"]["gain"]["own"]["psnr_db"]["ci95"], [1, 1])
        self.assertEqual(groups["still"]["gain"]["own"]["psnr_db"]["ci95"], [0.25, 1.75])

    def test_weighted_percentiles(self):
        # 独立穷举 4⁴ 种有序抽样，第 7 个和第 250 个为上下分位数。
        values = [0, 1, 2, 6]
        exact = sorted(sum(t) / 4 for t in itertools.product(values, repeat=4))
        self.assertEqual(interval(values), [exact[6], exact[249]])
        self.assertEqual(sum(w for _, w in draws(8)), 8**8)

    def test_missing_or_contradictory(self):
        for alter in (
            lambda d, r: d.update(split="validation"),
            lambda d, r: d.update(complete_vista_comparison=False),
            lambda d, r: d["sequences"].pop(),
            lambda d, r: d["sequences"].__setitem__(1, r),
            lambda d, r: r.update(path="walk"),
            lambda d, r: r.update(frames=16),
            lambda d, r: r["per_frame"].pop("general"),
            lambda d, r: r["per_frame"]["own"].pop(),
            lambda d, r: r["per_frame"]["own"][3].update(index=2),
            lambda d, r: r["per_frame"]["own"][1].update(temporal_mae=None),
            lambda d, r: r["per_frame"]["own"][0].pop("temporal_mae"),
            lambda d, r: r["per_frame"]["model"][0].update(temporal_mae=0),
            lambda d, r: r["per_frame"]["model"][2].update(ssim=True),
            lambda d, r: r["per_frame"]["model"][2].update(ssim=1.1),
            lambda d, r: r["per_frame"]["model"][2].update(psnr_db=float("nan")),
            lambda d, r: r["per_frame"]["model"][2].update(psnr_db=37),
            lambda d, r: r["scores"]["general"].update(ssim=0),
            lambda d, r: d["mean"]["walk"]["own"].update(psnr_db=39),
        ):
            data = sample()
            with self.subTest(line=alter.__code__.co_firstlineno):
                alter(data, data["sequences"][0])
                with self.assertRaises(ValueError):
                    compare(data)

    def test_malformed_numbers_and_keys(self):
        for text in ('{"a": 1, "a": 0}', "NaN", "Infinity", "1e500"):
            with self.subTest(text=text), self.assertRaises(ValueError):
                parse(text)


if __name__ == "__main__":
    unittest.main()
