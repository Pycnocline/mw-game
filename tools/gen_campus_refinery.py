#!/usr/bin/env python3
"""炼化厂区造型：`python3 -B tools/gen_campus_refinery.py [输出文件]`。

物料自西向东走：抽油机和原油罐区、常减压蒸馏、裂解炉和重整、聚合、球罐和装车台。
管廊贯穿全厂，火炬单独立在东北角，控制室隔着马路在南边。液体都在罐里或有围堰。
"""
import math
import sys
from pathlib import Path

from campus_kit import Site

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/refinery.txt"
SHELL, SKIN, DARK, RUST, RED = "panel", "plant_housing", "plate_casing", "iron_block", "plant_siding"
PIPES = ["dye_yellow", "copper_block", "panel", "dye_blue", "iron_block", "dye_red"]


def lamps(s, cx, cz, r, y):
    for dx, dz in ((r, 0), (-r, 0), (0, r), (0, -r)):
        s.put(cx + dx, y, cz + dz, "vault_lamp_lit")


def platform(s, cx, cz, r, y):
    """绕塔一圈的走台、栏杆和四盏灯。"""
    s.ring(cx, cz, r + 2, y, "catwalk_steel", 2.0)
    s.ring(cx, cz, r + 2, y + 1, "fence_steel")
    lamps(s, cx, cz, r + 2, y + 2)


def column(s, cx, cz, r, h, band, swage=None):
    """蒸馏塔：裙座、塔身、箍、分层走台、爬梯和塔顶馏出管。`swage` 以上收窄两格。"""
    s.disc(cx, cz, r + 2, (1, 2), "concrete")
    s.ring(cx, cz, r, (3, 6), DARK, 1.2)
    top = h
    for y in range(7, h + 1):
        rr = r - 2 if swage and y > swage else r
        s.disc(cx, cz, rr, y, band if y % 9 == 0 else SKIN)
    head = r - 2 if swage else r
    s.dome(cx, cz, head, top + 1, SHELL)
    for y in range(16, h, 11):
        rr = r - 2 if swage and y > swage else r
        platform(s, cx, cz, rr, y)
    for y in range(1, h + 1):
        rr = r - 2 if swage and y > swage else r
        s.put(cx, y, cz + rr + 1, "catwalk_ladder_steel")
    crown = top + int(head / 1.4) + 2
    s.box(cx, (crown - 1, crown + 3), cz, "copper_block")
    s.box((cx, cx + r + 3), crown + 3, cz, "copper_block")
    s.box(cx + r + 3, (10, crown + 3), cz, "copper_block")
    s.put(cx, crown + 4, cz, "dye_red")


def heater(s, x, z, stacks=1):
    """管式加热炉：架空的炉膛，观火孔发红，顶上收口接烟囱。"""
    xs, zs = (x, x + 18), (z, z + 10)
    for i in (x, x + 6, x + 12, x + 18):
        s.box(i, (1, 3), zs[0], "plant_column"), s.box(i, (1, 3), zs[1], "plant_column")
    s.box(xs, (4, 16), zs, RED)
    s.box((x + 1, x + 17), (5, 15), (z + 1, z + 9), "air")
    s.box((x + 1, x + 17), 5, (z + 1, z + 9), "hot_steel")
    for i in range(x + 2, x + 18, 3):
        s.put(i, 7, zs[1], "hot_steel"), s.put(i, 7, zs[0], "hot_steel")
    for k in range(3):
        s.box((x + 2 + k, x + 16 - k), 17 + k, (z + 1 + k, z + 9 - k), "plant_roof")
    s.box((x - 1, x + 19), 11, (zs[1] + 1, zs[1] + 2), "catwalk_steel")
    s.box((x - 1, x + 19), 12, zs[1] + 2, "fence_steel")
    for k in range(stacks):
        cx = x + 9 if stacks == 1 else x + 4 + k * 10
        for y in range(20, 45):
            s.ring(cx, z + 5, 2, y, "dye_red" if y > 38 and y % 4 < 2 else "concrete", 1.2)


def drum(s, x0, x1, y, z, r, key):
    """卧式罐：两个鞍座架着。"""
    for x in (x0 + 2, x1 - 2):
        s.box((x, x + 1), (1, y - r), (z - r + 1, z + r - 1), "concrete")
    for x in range(x0, x1 + 1):
        rr = r - 1 if x in (x0, x1) else r
        for j in range(-rr, rr + 1):
            for k in range(-rr, rr + 1):
                if j * j + k * k <= rr * rr + 1:
                    s.put(x, y + j, z + k, DARK if x % 7 == 0 else key)


def dike(s, xs, zs):
    s.box(xs, 0, zs, "cobble")
    for z in zs:
        s.box(xs, (1, 2), z, "concrete")
    for x in xs:
        s.box(x, (1, 2), zs, "concrete")


def ground(s):
    s.box((-146, 146), 0, (-96, 80), "gravel")
    s.road((-146, 146), (44, 52)), s.road((-64, -57), (-96, 43)), s.road((62, 69), (-96, 43))
    for x in range(-136, 146, 18):
        s.lamp(x, 42, 9), s.lamp(x, 55, 9)


def pumpjacks(s):
    """西端井场：三台抽油机，游梁停在不同相位。"""
    for i, (z, tilt) in enumerate(((-78, 3), (-52, 0), (-26, -3))):
        x = -134
        s.box((x - 6, x + 10), 0, (z - 4, z + 4), "concrete")
        for dz in (-2, 2):
            s.beam((x - 2, 1, z + dz), (x + 1, 10, z), "dye_yellow")
            s.beam((x + 4, 1, z + dz), (x + 1, 10, z), "dye_yellow")
        a, b = (x - 7, 11 + tilt, z), (x + 9, 11 - tilt, z)
        s.beam(a, b, "dye_yellow", 1)
        s.box((x - 9, x - 7), (8 + tilt, 13 + tilt), (z - 1, z + 1), DARK)
        s.box(x - 9, (1, 8 + tilt), z, "fence_steel")
        s.box((x + 7, x + 10), (1, 4), (z - 2, z + 2), "plant_column")
        s.beam((x + 8, 4, z), (b[0] - 1, b[1], z), "metal_block")
        s.box((x - 9, -124 + i), 1, z + 5, "copper_block")


def crude_tanks(s):
    dike(s, (-118, -68), (-92, -6))
    for cx, cz in ((-104, -76), (-82, -76), (-104, -49), (-82, -49), (-104, -22), (-82, -22)):
        s.tank(cx, cz, 9, 14, SKIN, RUST, top=SKIN)
        for y in range(2, 16):
            s.put(cx + 9, y, cz + 2, "copper_block")


def distillation(s):
    s.box((-54, 4), 0, (-70, -14), "concrete")
    heater(s, -52, -68, 2)
    column(s, -40, -32, 5, 72, RUST, swage=50)
    column(s, -16, -32, 8, 46, "copper_block")
    drum(s, -30, -6, 9, -60, 4, SHELL)
    for y, z in ((22, -32), (34, -32)):
        s.box((-35, -24), y, z, "dye_yellow")
    s.box((-52, -34), 9, (-57, -57), "copper_block"), s.box(-40, 9, (-57, -38), "copper_block")


def cracking(s):
    """裂解炉一排三座，南面四台串联的重整反应器。"""
    s.box((4, 58), 0, (-78, -10), "concrete")
    for x in (6, 32):
        heater(s, x, -76, 2)
    column(s, 12, -46, 4, 40, "dye_yellow")
    for i in range(4):
        cx = 24 + i * 10
        s.box((cx - 1, cx + 1), (1, 6), (-28, -26), DARK)
        s.sphere(cx, 10, -27, 4, SKIN, RUST)
        s.box((cx - 2, cx + 2), (13, 22), (-29, -25), SKIN)
        s.dome(cx, -27, 3, 23, SKIN)
        s.box(cx, (26, 28), -27, "copper_block")
        platform(s, cx, -27, 2, 17)
    s.box((24, 54), 28, -27, "copper_block")
    drum(s, 28, 52, 7, -14, 3, SHELL)


def polymer(s):
    """聚合厂房：敞开的南墙里三口聚合釜，屋顶立着料仓。"""
    xs, zs = (76, 130), (-44, -6)
    s.hall(xs, zs, 24, wall=RED, accent="dye_blue", bay=9, bands=((17, 19),), base="concrete")
    for x in (80, 98, 116):
        s.box((x, x + 10), (1, 14), zs[1], "air"), s.box((x - 1, x + 11), 15, zs[1], "dye_blue")
        cx = x + 5
        s.disc(cx, -20, 4, (5, 13), SHELL), s.dome(cx, -20, 4, 14, SKIN), s.ring(cx, -20, 4, 9, "copper_block")
        s.box(cx, (17, 24), -20, "metal_block")
        for d in (-3, 3):
            s.box(cx + d, (1, 4), -20, "plant_column")
    s.lights(xs, zs, 22, "vault_lamp_lit", (12, 10))
    for x in (82, 94, 106, 118):
        for d in (0, 1, 2, 3):
            s.ring(x + 3, -36, 1 + d, 27 + d, SHELL)
        s.tank(x + 3, -36, 4, 14, SKIN, "dye_blue", base=31)
        for dx in (0, 6):
            s.box(x + dx, (25, 30), -36, "plant_column")


def spheres(s):
    """球罐区：六个球各站在八条腿上，外面一圈围堰。"""
    dike(s, (74, 138), (-92, -52))
    for cx in (84, 106, 128):
        for cz in (-82, -62):
            for i in range(8):
                a = i / 8 * 6.2832
                s.box(round(cx + 6 * math.cos(a)), (1, 9), round(cz + 6 * math.sin(a)), "plant_column")
            s.sphere(cx, 11, cz, 8, SKIN, "dye_blue")
            s.ring(cx, cz, 9, 11, "catwalk_steel")
            s.box(cx, 20, cz, "fence_steel"), s.put(cx, 21, cz, "vault_lamp_lit")


def flare(s):
    """火炬：细高的立管、三向斜拉索，顶上一团火。"""
    cx, cz = 136, 26
    s.disc(cx, cz, 5, 1, "concrete")
    for y in range(2, 86):
        s.ring(cx, cz, 1.4, y, "dye_red" if y > 66 and (y // 4) % 2 else RUST, 1.5)
    for a in (0.6, 2.7, 4.8):
        s.beam((round(cx + 16 * math.cos(a)), 1, round(cz + 16 * math.sin(a))), (cx, 62, cz), "fence_steel")
    platform(s, cx, cz, 1, 78)
    s.ring(cx, cz, 2.4, 86, DARK, 1.4)
    # 火苗：下宽上尖、向西飘，边缘按固定花样缺几格。
    for k, r in enumerate((1.4, 2.4, 3.0, 2.8, 2.4, 1.8, 1.4, 1.0, 0.6)):
        lean, n = k * k // 14, int(r) + 1
        for i in range(-n, n + 1):
            for j in range(-n, n + 1):
                d = math.hypot(i, j)
                if d <= r and (d < r - 1 or (i * 5 + j * 3 + k * 7) % 4):
                    s.put(cx - lean + i, 87 + k, cz + j, "vault_lamp_lit" if d < 1.2 and k < 5 else "hot_steel")
    for x, y in ((-7, 97), (-8, 99), (-5, 96)):
        s.put(cx + x, y, cz, "hot_steel")


def loading(s):
    """装车台和成品堆场：顶棚下停着两辆罐车。"""
    xs, zs = (74, 120), (12, 34)
    for x in range(xs[0], xs[1] + 1, 11):
        for z in zs:
            s.box(x, (1, 11), z, "plant_column")
    s.box((xs[0] - 1, xs[1] + 1), 12, (zs[0] - 1, zs[1] + 1), "plant_roof")
    s.trusses(xs, zs, 11, 11, 1)
    for x in (80, 101):
        for dx in (1, 6, 12):
            s.box((x + dx, x + dx + 2), (1, 2), (20, 26), DARK)
        drum(s, x, x + 11, 6, 23, 3, SHELL)
        s.box((x + 12, x + 16), (3, 7), (21, 25), "dye_yellow"), s.box(x + 16, (5, 6), (22, 24), "glass")
    s.lights(xs, zs, 10, "vault_lamp_lit", (11, 8))


def control(s):
    """控制室：一层长房，整面带形窗；旁边一排卧罐。"""
    xs, zs = (-40, 4), (58, 72)
    s.hall(xs, zs, 7, wall="plant_wall", accent="dye_blue", bay=11, bands=((3, 5),), base="concrete")
    s.door(-20, zs[0], 4, 4)
    s.lights(xs, zs, 7, "vault_lamp_lit", (9, 7))
    s.vents((-36, 0), (60, 70), 9, (14, 8))
    s.box((xs[0] + 6, xs[0] + 7), (9, 16), (64, 65), "fence_steel"), s.put(xs[0] + 6, 17, 64, "dye_red")
    for x in range(20, 52, 8):
        s.tree(x, 64)
    for z in (8, 24):
        drum(s, -46, -18, 7, z, 4, SKIN), drum(s, -10, 18, 7, z, 4, SKIN)


def racks(s):
    s.pipe_rack((-118, -4), (130, -4), 11, PIPES)
    s.pipe_rack((-64, -92), (-64, -6), 16, PIPES[:4])
    s.pipe_rack((62, -92), (62, -6), 16, PIPES[2:])
    s.pipe_rack((-52, -90), (60, -90), 9, PIPES[:4])


def main():
    s = Site()
    ground(s), racks(s)
    for part in (pumpjacks, crude_tanks, distillation, cracking, polymer, spheres, flare, loading, control):
        part(s)
    s.view("overview", (-112, 66, 98), (8, 16, -30), 17.3)
    s.view("towers", (-52, 10, -10), (-26, 30, -40), 17.6)
    s.view("cracking", (60, 24, 14), (24, 14, -44), 17.6)
    s.view("spheres", (70, 32, -47), (108, 8, -76), 17.0)
    s.view("flare", (88, 34, 72), (130, 66, 24), 18.6)
    s.view("night", (-90, 48, 84), (10, 22, -36), 19.2)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text("gen_campus_refinery.py"), encoding="utf-8")
    print(out, len(s.cells), out.stat().st_size)


if __name__ == "__main__":
    main()
