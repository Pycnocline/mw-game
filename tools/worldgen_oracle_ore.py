"""矿床锚点、露头列与矿床信息的参考实现。区域表只读取数据文件里的矿种、权重和深度。"""

import json
from pathlib import Path

from worldgen_oracle_core import SEA_LEVEL, below, hash2, hash3, rotl

REGIONS = Path(__file__).resolve().parent.parent / "crates/mw-oredist/data/regions"
SALT = {"home": 0, "near": 1, "far": 2, "deep": 3, "reef": 4, "belt": 5}
CELL, MARGIN, PRESENT = 96, 16, 65
# 基础矿与露头方块一一对应；没有对应的主矿用通用露头。
BASIC = {"ore_" + n for n in (
    "iron copper coal tin zinc nickel sulfur quartz gold lead silver".split())}
# 外域露头与每矿床露头列数（待平衡）；其余种类 4 列。
EXPLICIT = {
    "near_titanium": ("outcrop_titanium", 4),
    "far_tungsten": ("outcrop_tungsten", 3),
    "deep_iridium": ("outcrop_iridium", 2),
}
DEFAULT_COLUMNS = 4


def load_region(name):
    return json.loads((REGIONS / f"{name}.json").read_text(encoding="utf-8"))


def outcrop_of(kind):
    """(露头方块名, 列数)。"""
    if kind["id"] in EXPLICIT:
        return EXPLICIT[kind["id"]]
    main = kind["main"][0]
    return ("outcrop_" + main[4:] if main in BASIC else "outcrop_generic", DEFAULT_COLUMNS)


def anchors_in(table, seed, height, x0, z0, x1, z1):
    """锚点落在闭矩形内的矿床，先按 z 格再按 x 格排列。"""
    kinds = table["kinds"]
    total = sum(k["weight"] for k in kinds)
    salt = 0x4F520000 + SALT[table["region"]] * 256
    span = CELL - 2 * MARGIN
    out = []
    for cz in range(z0 // CELL, z1 // CELL + 1):
        for cx in range(x0 // CELL, x1 // CELL + 1):
            def draw(slot, n):
                return below(hash2(seed, salt + slot, cx, cz), n)
            if draw(0, 100) >= PRESENT:
                continue
            x = cx * CELL + MARGIN + draw(1, span)
            z = cz * CELL + MARGIN + draw(2, span)
            if not (x0 <= x <= x1 and z0 <= z <= z1):
                continue
            pick, kind = draw(3, total), None
            for i, k in enumerate(kinds):
                if pick < k["weight"]:
                    kind = i
                    break
                pick -= k["weight"]
            k = kinds[kind]
            top = min(height(x, z) - 4, k["y"][1])
            if top < k["y"][0]:
                continue
            out.append({"x": x, "y": k["y"][0] + draw(4, top - k["y"][0] + 1),
                        "z": z, "kind": kind})
    return out


def outcrop_columns(seed, height, ax, az, count):
    """候选 0..count+2，偏移取同一散列的高位与旋转 32 位后的高位；取前 count 个合格且不重复的列。"""
    cols = []
    for i in range(count + 2):
        h = hash3(seed, 0x308, ax, az, i)
        x, z = ax + below(h, 7) - 3, az + below(rotl(h, 32), 7) - 3
        if height(x, z) > SEA_LEVEL and (x, z) not in cols:
            cols.append((x, z))
            if len(cols) == count:
                break
    return [list(c) for c in cols]


def body_cells(seed, kind, d):
    """矿体格数（含矿根）：椭球加 55..=100 的抖动，与 Rust 的 Deposit::block_at 同规则。"""
    r = kind["radius"]
    ry = max(r * 2 // 3, 2)
    n = 1
    for y in range(d["y"] - r, d["y"] + r + 1):
        for z in range(d["z"] - r, d["z"] + r + 1):
            for x in range(d["x"] - r, d["x"] + r + 1):
                dx, dy, dz = x - d["x"], y - d["y"], z - d["z"]
                if (dx, dy, dz) == (0, 0, 0):
                    continue
                scaled = ((dx * dx + dz * dz) * ry * ry + dy * dy * r * r) * 100
                jitter = 55 + below(hash3(seed, 0x306, x, y, z), 46)
                if scaled <= r * r * ry * ry * jitter:
                    n += 1
    return n


def band_of(table, y):
    b = table["bands"]
    return "shallow" if y >= b["shallow"][0] else "mid" if y >= b["mid"][0] else "deep"


def deposit_info(table, seed, d):
    k = table["kinds"][d["kind"]]
    parts = [k["main"], *k["companions"], *([k["trace"]] if k.get("trace") else [])]
    return {"center": [d["x"], d["y"], d["z"]], "main": k["main"][0],
            "comp": [[n, w] for n, w in parts], "band": band_of(table, d["y"]),
            "remaining": body_cells(seed, k, d), "root": [d["x"], d["y"], d["z"]]}


def archive_marks(table, seed, height, kind, at):
    """档案柜标出的矿床 [x, y, z, 知识等级, 主矿]。只用锚点，不必数矿体。"""
    ax, az = at

    def d2(d):
        return (d["x"] - ax) ** 2 + (d["z"] - az) ** 2

    def window(r):
        return anchors_in(table, seed, height, ax - r, az - r, ax + r, az + r)

    def row(d, level):
        return [d["x"], d["y"], d["z"], level, table["kinds"][d["kind"]]["main"][0]]

    if kind == "far":
        ring = [d for d in window(2048) if 1024 ** 2 <= d2(d) <= 2048 ** 2]
        return [row(d, 1) for d in sorted(ring, key=lambda d: (d2(d), d["x"], d["z"]))[:3]]
    r = 256
    while True:
        best = sorted(window(r), key=lambda d: (d2(d), d["x"], d["y"], d["z"]))[:3]
        if r >= 2048 or (len(best) == 3 and all(d2(d) <= r * r for d in best)):
            break
        r *= 2
    return [row(d, 1) for d in best] if kind == "near" else [row(d, 2) for d in best[:1]]
