"""参考实现自测：已知向量、解析可算的数量、性质与区间，不依赖 Rust。"""

import math
import unittest

import worldgen_oracle as oracle
import worldgen_oracle_ore as ore
import worldgen_oracle_ruin as ruin
from worldgen_oracle_core import SEA_LEVEL, below, height_model, mix64, roll


class Hashing(unittest.TestCase):
    def test_splitmix64_first_outputs(self):
        # splitmix64 公布的前两个输出（状态 0 起，每次加 γ 再混合）。
        self.assertEqual(mix64(0), 0xE220A8397B1DCDAF)
        self.assertEqual(mix64(0x9E3779B97F4A7C15), 0x6E789E6AA1B965F4)

    def test_below_edges(self):
        self.assertEqual(below(0, 7), 0)
        self.assertEqual(below((1 << 64) - 1, 7), 6)
        self.assertEqual(below(1 << 63, 10), 5)


class Deposits(unittest.TestCase):
    def test_window_split_and_negative_coordinates(self):
        t, h = ore.load_region("near"), height_model("terrace")
        whole = ore.anchors_in(t, 5, h, -400, -400, 400, 400)
        part = ore.anchors_in(t, 5, h, -100, -300, 150, 20)
        want = [d for d in whole if -100 <= d["x"] <= 150 and -300 <= d["z"] <= 20]
        self.assertEqual(part, want)
        self.assertTrue(any(d["x"] < 0 and d["z"] < 0 for d in whole))

    def test_density_within_binomial_interval(self):
        # 平地上 100x100 个单元、出现率 65%：期望 6500，标准差约 48，取 +-4.5 sigma。
        t = ore.load_region("home")
        n = 0
        for cx in range(100):
            for cz in range(100):
                x, z = cx * 96, cz * 96
                n += len(ore.anchors_in(t, 11, lambda a, b: 80, x, z, x + 95, z + 95))
        # 种类过滤（深度带不足）在平地 80 处不会触发：顶 = min(76, y_max) >= 各 y_min。
        sigma = math.sqrt(10000 * 0.65 * 0.35)
        self.assertLess(abs(n - 6500), 4.5 * sigma)

    def test_columns_distinct_near_and_above_sea(self):
        h = height_model("terrace")
        for i in range(300):
            ax, az = i * 37 - 5000, 4000 - i * 53
            cols = ore.outcrop_columns(9, h, ax, az, 4)
            self.assertEqual(len({tuple(c) for c in cols}), len(cols))
            for x, z in cols:
                self.assertTrue(abs(x - ax) <= 3 and abs(z - az) <= 3)
                self.assertGreater(h(x, z), SEA_LEVEL)
        # 平地上每个矿床恰好 count 列，且 x、z 偏移都覆盖 -3..=3。
        flat = lambda a, b: 70
        xs, zs = set(), set()
        for i in range(300):
            cols = ore.outcrop_columns(9, flat, i * 11, -i * 7, 3)
            self.assertEqual(len(cols), 3)
            xs |= {c[0] - i * 11 for c in cols}
            zs |= {c[1] + i * 7 for c in cols}
        self.assertEqual((xs, zs), (set(range(-3, 4)),) * 2)

    def test_outcrop_names(self):
        names = {k["id"]: ore.outcrop_of(k)[0] for r in ("home", "near", "far", "deep")
                 for k in ore.load_region(r)["kinds"]}
        self.assertEqual(names["near_titanium"], "outcrop_titanium")
        self.assertEqual(names["home_iron"], "outcrop_iron")
        self.assertEqual(names["home_bauxite"], "outcrop_generic")


class Islands(unittest.TestCase):
    def test_two_outcrops_per_crystal_or_slag_island(self):
        seen = set()
        for seed in (1, 2, 3):
            for cx in range(-20, 20):
                for cz in range(-20, 20):
                    p = ruin.island_in_cell(seed, cx, cz)
                    if not p:
                        continue
                    seen.add(p["theme"])
                    outs = ruin.island_outcrops(p)
                    self.assertEqual(len(outs), 0 if p["theme"] == "tundra" else 2)
                    for o in outs:
                        self.assertEqual(o[1], p["center"][1])
                        self.assertNotEqual(o, p["center"])
                        r2 = (o[0] - p["center"][0]) ** 2 + (o[2] - p["center"][2]) ** 2
                        self.assertTrue(0 < r2 <= p["radius"] ** 2)
        self.assertEqual(seen, {"crystal", "slag", "tundra"})


class Ruins(unittest.TestCase):
    def test_flat_anchor_count_equals_present_cells(self):
        # 平地 70：只有出现判定（roll0 < 3000）能淘汰单元，数量可只靠散列独立数出。
        flat = height_model("flat70")
        for seed in (3, -3):
            cells = [(cx, cz) for cx in range(-30, 30) for cz in range(-30, 30)
                     if roll(seed, ruin.RUIN, cx, 0, cz) < 3000]
            found = ruin.ruin_anchors_in(seed, flat, [-30 * 128, -30 * 128], [30 * 128 - 1] * 2)
            self.assertEqual(len(found), len(cells))
            sigma = math.sqrt(3600 * 0.3 * 0.7)
            self.assertLess(abs(len(cells) - 1080), 4.5 * sigma)

    def test_spacing_and_archive_rooms(self):
        flat = height_model("flat70")
        found = ruin.ruin_anchors_in(8, flat, [-3000, -3000], [3000, 3000])
        for i, a in enumerate(found):
            for b in found[i + 1:]:
                self.assertGreaterEqual(max(abs(a["x"] - b["x"]), abs(a["z"] - b["z"])), 49)
            plan = ruin.plan_ruin(8, a, a["x"] // 128, a["z"] // 128)
            for layer in plan["layers"]:
                taken = {layer["arrival"], layer["stair"], *layer["chests"]}
                room = layer["archive_room"]
                if layer["k"] == 2:
                    self.assertIsNone(room)
                else:
                    self.assertTrue(room is not None and room not in taken)

    def test_query_ignores_rect_split(self):
        h = height_model("gentle")
        whole = ruin.ruin_anchors_in(4, h, [-500, -500], [500, 500])
        left = ruin.ruin_anchors_in(4, h, [-500, -500], [0, 500])
        right = ruin.ruin_anchors_in(4, h, [1, -500], [500, 500])
        both = {(a["x"], a["z"]) for a in left + right}
        self.assertEqual({(a["x"], a["z"]) for a in whole}, both)


class Fixture(unittest.TestCase):
    def test_file_matches_the_oracle(self):
        self.assertEqual(oracle.main(["--check"]), 0)


if __name__ == "__main__":
    unittest.main()
