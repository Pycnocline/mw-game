#!/usr/bin/env python3
"""钢铁厂区造型：`python3 -B tools/gen_campus_steel.py [输出文件]`。

物料自西向东走：料场、两座高炉和热风炉、转炉车间；铁水沿轨道过去，钢坯折回南边的长轧线。
东北角是焦炉和煤气柜。液态金属都放在有边的槽和罐里。
"""
import math
import sys
from pathlib import Path

from campus_kit import Site

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/steel.txt"
HOT, MOLTEN, DARK, RUST, RED = "hot_steel", "lava", "plate_casing", "iron_block", "plant_siding"


def rails(s, xs, z):
    s.box(xs, 0, (z - 2, z + 2), "gravel")
    for x in range(xs[0], xs[1] + 1, 2):
        s.box(x, 0, (z - 2, z + 2), "log_pine")
    for d in (-1, 1):
        s.box(xs, 1, z + d, "catwalk_steel")


def ground(s):
    s.box((-146, 146), 0, (-92, 74), "gravel")
    s.road((-146, 146), (60, 68)), s.road((-76, -69), (-92, 59)), s.road((24, 31), (-92, 10))
    rails(s, (-60, 96), -4), rails(s, (-140, 96), 5)
    for x in range(-136, 146, 18):
        s.lamp(x, 58, 9, "vault_lamp_lit"), s.lamp(x, 10, 9, "vault_lamp_lit")


def stockyard(s):
    """三条长料堆，中间立一台取料机，斜廊把料送上炉顶。"""
    for z, key in ((-70, "coal_block"), (-44, "red_sand"), (-18, "limestone")):
        for t in range(-140, -88):
            crest = 9 + (t * 7 + z) % 3 - max(0, abs(t + 114) - 20) // 2
            for d in range(-10, 11):
                top = crest - abs(d)
                if top > 0:
                    s.box(t, (1, top), z + d, key)
    s.box((-141, -87), 0, -57, "metal_block"), s.box((-141, -87), 0, -31, "metal_block")
    x = -106
    s.box((x - 3, x + 3), (1, 3), (-60, -54), "dye_yellow"), s.box((x - 1, x + 1), (4, 14), (-58, -56), "dye_yellow")
    s.beam((x, 12, -57), (x, 10, -36), "dye_yellow", 1), s.beam((x, 14, -57), (x, 18, -66), "dye_yellow", 1)
    s.beam((x, 20, -57), (x, 12, -38), "metal_block"), s.beam((x, 20, -57), (x, 19, -66), "metal_block")
    s.box(x, (14, 20), -57, "plant_column"), s.box((x - 2, x + 2), (16, 19), (-68, -64), "coal_block")
    for a in range(24):
        s.put(x + 2, 10 + 5 * math.cos(a / 24 * 6.283), -36 + 5 * math.sin(a / 24 * 6.283), RUST)


def furnace(s, cx, cz, start):
    """高炉：炉缸、炉腹、收分的炉身，四角塔架和平台，炉顶四根上升管汇成下降管。"""
    def radius(y):
        if y < 9:
            return 8
        if y < 16:
            return 8 + (y - 9) * 0.35
        return max(5, 10.5 - (y - 16) * 0.17)
    for y in range(1, 50):
        key = "brick" if y < 9 else RUST if y % 6 else "metal_block"
        s.ring(cx, cz, radius(y), y, key, 1.6)
    s.disc(cx, cz, 7, (1, 7), MOLTEN), s.disc(cx, cz, 5, 50, "metal_block")
    # 风口带：一圈亮点和围管。
    for y, r, key in ((10, 9, None), (13, 12, "copper_block")):
        s.ring(cx, cz, r, y, key or "metal_block", 1)
    for dx, dz in ((9, 0), (-9, 0), (0, 9), (0, -9), (6, 6), (-6, 6), (6, -6), (-6, -6)):
        s.box(cx + dx, (10, 11), cz + dz, HOT)
    for y in range(18, 52, 8):
        r = 13 if y < 30 else 11
        s.box((cx - r, cx + r), y, (cz - r, cz + r), "catwalk_steel")
        s.disc(cx, cz, radius(y) - 0.5, y, RUST)
        for d in (-r, r):
            s.box((cx - r, cx + r), y + 1, cz + d, "fence_steel"), s.box(cx + d, y + 1, (cz - r, cz + r), "fence_steel")
            s.put(cx + d, y + 2, cz + d, "vault_lamp_lit"), s.put(cx + d, y + 2, cz - d, "vault_lamp_lit")
    for dx in (-11, 11):
        for dz in (-11, 11):
            s.box(cx + dx, (1, 60), cz + dz, "plant_column")
            for y in range(4, 56, 12):
                s.beam((cx + dx, y, cz - 11), (cx + dx, y + 11, cz + 11), "plant_truss")
    for dx, dz in ((-3, -3), (3, -3), (-3, 3), (3, 3)):
        s.box((cx + dx, cx + dx + 1), (50, 64), (cz + dz, cz + dz + 1), "panel")
    s.box((cx - 4, cx + 5), (63, 66), (cz - 4, cz + 5), "panel"), s.box((cx - 11, cx + 11), 60, (cz - 11, cz - 11), "plant_truss")
    s.beam((cx, 64, cz), (cx + 17, 28, cz - 14), "panel", 3)
    s.tank(cx + 19, cz - 14, 5, 24, "panel", RUST)
    # 三座热风炉，圆顶。
    for i in range(3):
        x = cx - 18 + i * 13
        s.tank(x, cz - 28, 5, 33, "concrete", RUST), s.dome(x, cz - 28, 5, 34, "metal_block")
        s.box((x, x + 1), (12, 13), (cz - 23, cz - 12), "copper_block")
    s.stack(cx + 21, cz - 29, 3, 74, "concrete", "dye_red")
    s.gallery(start, (cx - 5, 53, cz), "metal_block", "plant_window_band", w=4, h=4, leg=16)
    # 出铁场：南面敞开，铁沟一路流到轨道边的铁水罐。
    xs, zs = (cx - 14, cx + 14), (cz + 12, cz + 32)
    s.box(xs, (1, 3), zs, "brick")
    for x in xs:
        for z in range(zs[0], zs[1] + 1, 5):
            s.box(x, (4, 16), z, "plant_column")
        s.box(x, (11, 16), zs, RED)
    s.box((xs[0] - 2, xs[1] + 2), 17, (zs[0] - 2, zs[1] + 2), "plant_roof")
    s.box((xs[0] + 5, xs[1] - 5), (18, 20), (zs[0] + 3, zs[1] - 3), RED), s.box((xs[0] + 4, xs[1] - 4), 21, (zs[0] + 2, zs[1] - 2), "plant_roof")
    s.trusses(xs, zs, 16, 7, 2)
    s.box((cx - 1, cx + 1), 3, (cz + 8, zs[1]), "kiln_brick"), s.box(cx, 3, (cz + 8, zs[1] - 1), MOLTEN)
    for side in (-7, 7):
        s.box((min(cx, cx + side), max(cx, cx + side)), 3, cz + 22, MOLTEN), s.box(cx + side, 3, (cz + 22, zs[1] - 1), MOLTEN)
    for x in (cx - 7, cx, cx + 7):
        s.box(x, (2, 3), zs[1], HOT)


def torpedo(s, x, z):
    """鱼雷罐车：横放的圆罐，罐口亮着。"""
    for i in range(-7, 8):
        r = 3.2 if abs(i) < 5 else 2.2
        for j in range(-3, 4):
            for k in range(-3, 4):
                if j * j + k * k <= r * r:
                    s.put(x + i, 5 + j, z + k, DARK)
    s.box((x - 1, x + 1), 8, (z - 1, z + 1), HOT)
    for d in (-7, 6):
        s.box((x + d, x + d + 1), 2, (z - 1, z + 1), "metal_block")


def converter(s):
    """转炉车间：高大的深色厂房，南面开三跨，看得见倾倒的转炉。"""
    xs, zs = (36, 94), (-58, -14)
    s.hall(xs, zs, 42, wall=RED, accent="dye_yellow", bay=10, bands=((30, 33),), base="concrete")
    s.box((xs[0] + 8, xs[1] - 8), (44, 52), (zs[0] + 10, zs[1] - 10), RED), s.box((xs[0] + 7, xs[1] - 7), 53, (zs[0] + 9, zs[1] - 9), "plant_roof")
    s.box((xs[0] + 8, xs[1] - 8), (47, 49), zs[1] - 10, "plant_window_band")
    for i, x in enumerate((40, 58, 76)):
        s.box((x, x + 13), (1, 24), zs[1], "air")
        s.box((x - 1, x + 14), 25, zs[1], "dye_yellow")
        cx, cy, cz = x + 6, 15, -30
        tilt = i == 1
        # 逐个落点反推炉内坐标，倾倒的炉壳才不会漏缝。
        sin, cos = (0.707, 0.707) if tilt else (0.0, 1.0)
        for y, z in ((y, z) for y in range(-10, 11) for z in range(-10, 11)):
            dy, c = y * cos + z * sin, z * cos - y * sin
            if not -7.5 <= dy < 7.5:
                continue
            r = 5.5 if dy < 3 else 5.5 - (dy - 2) * 0.55
            for a in range(-6, 7):
                d = (a * a + c * c) ** 0.5
                if d <= r:
                    s.put(cx + a, cy + y, cz + z, HOT if d < r - 1.6 and dy > -5 else RUST)
        for d in (-8, 7):
            s.box((cx + d, cx + d + 1), (1, 16), (cz - 1, cz + 1), "metal_block")
        if tilt:
            s.box((cx - 1, cx + 1), (8, 17), cz + 9, HOT)
            s.box((cx - 4, cx + 4), (3, 8), (cz + 5, cz + 13), RUST), s.box((cx - 3, cx + 3), (5, 8), (cz + 6, cz + 12), HOT)
        else:
            s.box((cx - 1, cx + 1), (24, 40), (cz - 1, cz + 1), "copper_block")
    s.box((xs[0] + 1, xs[1] - 1), (30, 31), (-22, -20), "dye_yellow"), s.box((60, 66), (26, 29), (-23, -19), "dye_yellow")
    s.lights(xs, zs, 28, "vault_lamp_lit", (14, 12))
    for x in (44, 64, 84):
        s.stack(x, -66, 3, 62, "concrete", "dye_red")


def rolling(s):
    """连铸加轧线：两百格长的敞廊，红热钢坯沿辊道一路变薄变暗。"""
    xs, zs = (-62, 134), (18, 48)
    s.hall(xs, zs, 17, wall=RED, accent="dye_yellow", bay=12, bands=((9, 11),), base="concrete")
    for x in range(xs[0] + 2, xs[1] - 10, 12):
        s.box((x, x + 8), (1, 8), zs[0], "air"), s.box((x, x + 8), (1, 8), zs[1], "air")
    s.box((xs[0] + 4, xs[1] - 4), (18, 20), (29, 37), "plant_window_band"), s.box((xs[0] + 3, xs[1] - 3), 21, (28, 38), "plant_roof")
    s.trusses(xs, zs, 17, 12, 2)
    s.box((xs[0] + 3, xs[1] - 3), 1, (28, 38), "panel"), s.box((xs[0] + 3, xs[1] - 3), 2, (29, 37), "metal_block")
    # 东端连铸：弧形下来的铸坯。
    s.box((112, 126), (3, 14), (27, 39), "plant_column"), s.box((113, 125), (3, 13), (28, 38), "air")
    s.box((111, 127), 14, (26, 40), "catwalk_steel"), s.box((116, 122), (12, 15), (30, 36), RUST), s.box((117, 121), 15, (31, 35), HOT)
    for i in range(10):
        s.box((119 - i, 121 - i), 12 - i, (31, 35), HOT)
    for k, x in enumerate(range(98, -58, -13)):
        size = 9 if k < 9 else 6
        key = HOT if k < 7 else "cooling_steel" if k < 11 else "metal_block"
        s.box((x - size, x), 3, (31, 35), key)
        if k % 2:
            for z in (28, 38):
                s.box((x + 1, x + 3), (3, 10), z, "dye_yellow")
            s.box((x + 1, x + 3), (8, 11), (28, 38), "dye_yellow"), s.box((x + 1, x + 3), (4, 6), (29, 37), "metal_block")
            s.box(x + 2, 12, (30, 36), "vault_lamp_lit")
    for i, x in enumerate(range(-58, -36, 7)):
        for z in (23, 43):
            s.ring(x, z, 2.4, (2, 5), "metal_block", 1.6)
    s.lights(xs, (18, 48), 15, "vault_lamp_lit", (12, 9))


def coke(s):
    """焦炉：一长排炉门，门缝发红；推焦车和熄焦塔。"""
    xs = (104, 142)
    s.box(xs, (1, 12), (-84, -72), "brick"), s.box((xs[0] - 1, xs[1] + 1), 13, (-85, -71), "concrete")
    for x in range(xs[0] + 1, xs[1], 3):
        s.box(x, (3, 10), -71, HOT if x % 4 else RUST), s.box(x, (3, 10), -85, RUST)
        s.box(x, 14, -78, "metal_block"), s.put(x, 14, -74, HOT)
    s.box(xs, (16, 17), (-81, -80), "copper_block")
    rails(s, xs, -66)
    s.box((116, 124), (2, 9), (-68, -64), "dye_yellow"), s.box((117, 123), (6, 9), (-67, -65), HOT)
    s.stack(138, -56, 3, 60, "brick", "marble")


def gas(s):
    """煤气柜：外面一圈导轨架，里面的钟罩停在半高。"""
    cx, cz = 120, -30
    s.disc(cx, cz, 15, (1, 26), "vault_prism_block"), s.dome(cx, cz, 15, 27, "panel")
    for y in range(4, 27, 5):
        s.ring(cx, cz, 15, y, "panel")
    for i in range(16):
        a = i / 16 * 6.2832
        x, z = round(cx + 17 * math.cos(a)), round(cz + 17 * math.sin(a))
        s.box(x, (1, 44), z, "plant_column")
    for y in (14, 29, 44):
        s.ring(cx, cz, 17.4, y, "plant_truss", 1)
    s.pipe_rack((36, -88), (102, -88), 9, ["dye_yellow", "copper_block", "panel", "dye_blue"])
    s.pipe_rack((98, -87), (98, -2), 9, ["dye_yellow", "copper_block", "panel", "dye_blue"])


def slag(s):
    """渣坑：石墙围住的一片还没凉透的渣。"""
    s.box((-66, -44), 0, (14, 14), "cobble")
    s.box((-140, -86), (0, 2), (14, 46), "cobble"), s.box((-138, -88), (1, 2), (16, 44), "air")
    for x in range(-138, -87):
        for z in range(16, 45):
            v = (x * 37 + z * 91 + x * z) % 11
            near = abs(x + 112) / 20 + abs(z - 30) / 12
            s.put(x, 0, z, MOLTEN if near < 0.7 or (near < 1.1 and v < 5) else "slag_rock" if v < 7 else "cooled_basalt")


def main():
    s = Site()
    ground(s), stockyard(s)
    furnace(s, -42, -44, (-88, 4, -44)), furnace(s, 4, -44, (-66, 4, -40))
    for part in (converter, rolling, coke, gas, slag):
        part(s)
    for x in (-42, 4, 60):
        torpedo(s, x, -4)
    s.view("overview", (-96, 58, 96), (14, 16, -22), 17.3)
    s.view("furnace", (-79, 9, 20), (-26, 30, -40), 18.0)
    s.view("casthouse", (-50, 8, -14), (-38, 7, -40), 18.9)
    s.view("converter", (64, 10, 7), (64, 14, -30), 18.5)
    s.view("rolling", (84, 8, 26), (40, 4, 34), 18.2)
    s.view("night", (-112, 44, 78), (0, 18, -24), 19.2)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text("gen_campus_steel.py"), encoding="utf-8")
    print(out, len(s.cells), out.stat().st_size)


if __name__ == "__main__":
    main()
