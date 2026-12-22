#!/usr/bin/env python3
"""耗液设备的配套核算：从数据与规则常量算出每台设备要配几台上游机器，超出区间就失败。

规则（目标区间，改数值时只需重跑）：在耗液设备最快的节奏下，链上每种上游机器都不超过一台
就供得上，且最忙的那种至少忙四分之一。前者保证造得起，后者保证这条链看得出来。
用法：python3 -B tools/check_fluid_balance.py
"""
import json
import math
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "crates/mw-content/data"
LOW, HIGH = 0.25, 1.0


def constant(path, name):
    found = re.search(rf"const {name}: \w+ = ([\d_]+);", (ROOT / path).read_text(encoding="utf-8"))
    if not found:
        raise SystemExit(f"{path} 里找不到常量 {name}")
    return int(found.group(1).replace("_", ""))


def fluid_recipes():
    """配方键到配方；同一工位的高档配方不取，按最低档机器核算。"""
    out = {}
    for name in ("chem1.json", "shell_chem.json", "shell_machines.json", "power_shard.json"):
        data = json.loads((DATA / name).read_text(encoding="utf-8"))
        for r in data.get("fluid_recipes", []):
            out[r["key"]] = r
    return out


def resolver():
    src = "crates/mw-endgame/src/resolver.rs"
    need = constant(src, "WORKING_FLUID_ML")
    back = constant(src, "RETURN_FLUID_ML")
    base_ms = constant(src, "BASE_BATCH_MS")
    # 时滞环最高三级：批时长是基础时长的四分之一。
    seconds = base_ms / 1000 / 4
    loss = need - back
    # (配方键, 每批要这台机器经手的产出或投入毫升数)
    chain = [("split_water", loss), ("mix_resolver_medium", loss), ("cool_hot_medium", back)]
    return "天体解析炉", seconds, need, back, chain


def rate(recipe, fluid_in_or_out):
    side, fluid = fluid_in_or_out
    ml = sum(n for f, n in recipe[side] if f == fluid)
    return ml / (recipe["time_ms"] / 1000)


# 每条配方按哪一侧的哪种流体计能力。
MEASURE = {
    "split_water": ("outputs", "hydrogen"),
    "mix_resolver_medium": ("inputs", "hydrogen"),
    "cool_hot_medium": ("inputs", "resolver_medium_hot"),
}


def evaluate(device, recipes):
    name, seconds, need, back, chain = device
    lines = [f"{name}：每批 {need} 毫升，返还 {back} 毫升，最快 {seconds:.0f} 秒一批"]
    busiest = 0.0
    for key, per_batch in chain:
        machines = per_batch / seconds / rate(recipes[key], MEASURE[key])
        busiest = max(busiest, machines)
        lines.append(f"  {key}: 每台解析炉要 {machines:.2f} 台（向上取整 {math.ceil(machines)}）")
    ok = LOW <= busiest <= HIGH
    lines.append(f"  最忙的上游 {busiest:.2f}，目标区间 {LOW}–{HIGH}：{'通过' if ok else '超出'}")
    return ok, lines


def main():
    ok, lines = evaluate(resolver(), fluid_recipes())
    print("\n".join(lines))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
