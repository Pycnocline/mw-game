"""世界放置规则（Issue #1669）的独立参考实现与固件生成器。

用法：`python3 -B tools/worldgen_oracle.py` 写出 fixtures/worldgen/late-placement-v1.json；
加 `--check` 只比对文件是否与重新推导的结果一致。Rust 测试读这份文件做比对，
期望值只来自本程序，不取自被测实现。规则与盐值见 docs/design/world/late-placement.md。
"""

import json
import sys
from pathlib import Path

import worldgen_oracle_orbit as orbit
import worldgen_oracle_ore as ore
import worldgen_oracle_plot as plot
import worldgen_oracle_ruin as ruin
from worldgen_oracle_core import below, hash3, height_model

OUT = Path(__file__).resolve().parent.parent / "fixtures/worldgen/late-placement-v1.json"
SEEDS = [42, -987654321]
I64_MIN, I64_MAX = -(1 << 63), (1 << 63) - 1


def hash_cases():
    cases = []
    for seed in (0, 42, -7, I64_MAX, I64_MIN):
        for purpose, x, y, z in ((0x308, 0, 0, 0), (0x5255_0100, -13, 5, 99), (7, I64_MIN, -1, I64_MAX)):
            h = hash3(seed, purpose, x, y, z)
            cases.append({"seed": seed, "purpose": purpose, "x": x, "y": y, "z": z,
                          "hash": f"{h:016x}", "below7": below(h, 7), "below10000": below(h, 10000)})
    return cases


def deposit_cases():
    cases = []
    rects = [[-200, -200, 200, 200], [-300, -150, 100, 250]]
    height = height_model("terrace")
    for region in ("home", "near", "far", "deep"):
        table = ore.load_region(region)
        for seed in SEEDS:
            for ri, rect in enumerate(rects):
                found = ore.anchors_in(table, seed, height, *rect)
                entry = {"region": region, "seed": seed, "height": "terrace", "rect": rect,
                         "anchors": []}
                for d in found:
                    name, count = ore.outcrop_of(table["kinds"][d["kind"]])
                    d = dict(d, outcrop=name, count=count,
                             columns=ore.outcrop_columns(seed, height, d["x"], d["z"], count))
                    entry["anchors"].append(d)
                # 矿床信息逐格计数较慢，只对第一个矩形、第一个种子给出。
                if ri == 0 and seed == SEEDS[0]:
                    entry["info"] = [ore.deposit_info(table, seed, d) for d in found]
                cases.append(entry)
    return cases


def island_cases():
    cases = []
    for seed in SEEDS:
        islands = []
        for cz in range(-3, 4):
            for cx in range(-3, 4):
                p = ruin.island_in_cell(seed, cx, cz)
                if p:
                    islands.append(dict(p, cell=[cx, cz], outcrops=ruin.island_outcrops(p)))
        cases.append({"seed": seed, "islands": islands})
    return cases


def ruin_cases():
    cases = []
    for name, rect in (("flat70", [-600, -600, 600, 600]), ("gentle", [-700, -500, 500, 700])):
        height = height_model(name)
        for seed in SEEDS:
            found = ruin.ruin_anchors_in(seed, height, rect[:2], rect[2:])
            plans = [dict(a, **ruin.plan_ruin(seed, a, a["x"] // 128, a["z"] // 128))
                     for a in found]
            cases.append({"seed": seed, "height": name, "rect": rect, "anchors": plans})
    return cases


def archive_cases():
    table = ore.load_region("home")
    height = height_model("terrace")
    cases = []
    for seed in SEEDS:
        for at in ([0, 0], [-1234, 777]):
            marks = {k: ore.archive_marks(table, seed, height, k, at)
                     for k in ("near", "far", "deep")}
            cases.append({"seed": seed, "height": "terrace", "ruin": at, "marks": marks})
    return cases


def compass_cases():
    height = height_model("flat70")
    return [{"seed": seed, "height": "flat70", "from": [x, z],
             "bearing": ruin.compass(seed, height, (x, z))}
            for seed in SEEDS for x in (-500, 0, 333) for z in (-90, 410, 1000)]


def orbit_cases():
    cases = []
    for region in ("home", "deep", "reef"):
        for seed in SEEDS:
            for rect in ([-2000, -2000, 2000, 2000], [100, -900, 1900, 700]):
                cases.append({"region": region, "seed": seed, "rect": rect,
                              "slots": orbit.orbit_slots_in(region, seed, rect)})
    return cases


def plot_cases():
    cells = plot.spiral(65536)
    picks = [*range(30), 99, 100, 101, 4095, 4096, 65024, 65025, 65279, 65534, 65535]
    xs = (-16385, -16384, -97, -1, 0, 30, 31, 32, 70, 95, 96, 97, 159, 16351, 16383, 16384)
    blocks = [[x, y, z, plot.block_at((x, y, z))]
              for x in xs for y in (62, 63, 64, 65, 127, 128, 129) for z in (-97, 31, 32, 50, 96)]
    return {"spiral": [[n, *cells[n]] for n in picks], "blocks": blocks}


def build():
    return {"version": 1, "hash": hash_cases(), "deposits": deposit_cases(),
            "islands": island_cases(), "ruins": ruin_cases(),
            "archives": archive_cases(), "compass": compass_cases(),
            "orbits": orbit_cases(), "plots": plot_cases()}


def main(argv):
    text = json.dumps(build(), separators=(",", ":"), ensure_ascii=False) + "\n"
    if "--check" in argv:
        if OUT.read_text(encoding="utf-8") != text:
            print("fixtures/worldgen/late-placement-v1.json 与参考实现不一致")
            return 1
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(text, encoding="utf-8")
    print(f"写出 {OUT}，{len(text)} 字节")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
