#!/usr/bin/env python3
"""电池厂区造型：`python3 -B tools/gen_campus_battery.py [输出文件]`。

物料自西向东走：粉料筒仓和电解液罐区、极片车间、干燥房里的电芯装配、化成库、
成组车间和储能柜堆场。屋顶是成排的除湿机组，配电站在北边，办公楼隔着马路在南边。
"""
import sys
from pathlib import Path

from campus_kit import Site

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/battery.txt"
WHITE, SKIN, DARK, BLUE, METAL = "plant_housing", "plant_siding", "plate_casing", "dye_blue", "iron_block"


def ground(s):
    s.box((-168, 168), 0, (-100, 92), "gravel")
    s.road((-168, 168), (36, 44)), s.road((-168, 168), (-60, -53))
    s.road((-104, -97), (-52, 35)), s.road((134, 141), (-52, 35))
    for x in range(-160, 168, 18):
        s.lamp(x, 34, 9), s.lamp(x, 47, 9)


def openings(s, xs, z, width=9, gap=7, height=9):
    """南墙上一排大玻璃观察窗，能看见里面的设备。"""
    for x in range(xs[0] + 4, xs[1] - width, width + gap):
        s.box((x, x + width), (2, height), z, "glass")
        s.box((x - 1, x + width + 1), height + 1, z, "plant_column")


def dryer(s, x, z, y):
    """除湿机组：机箱、立着的转轮和两根风管。"""
    s.box((x, x + 9), (y, y + 4), (z, z + 6), WHITE)
    s.box((x, x + 9), y + 2, z + 6, BLUE)
    for i in range(-3, 4):
        for j in range(-3, 4):
            if i * i + j * j <= 10:
                s.put(x + 12 + 0, y + 3 + j, z + 3 + i, "copper_block" if i * i + j * j > 3 else DARK)
    s.box((x + 10, x + 11), (y + 2, y + 3), (z + 2, z + 4), METAL)
    s.box((x + 2, x + 3), (y + 5, y + 7), (z + 2, z + 3), METAL)
    s.box((x + 2, x + 3), y + 7, (z + 4, z + 9), METAL)


def silos(s):
    """西端：镍粉、锂盐、石墨粉各两座带腿料仓，上面一条输送廊。"""
    for i, band in enumerate(("copper_block", "panel", DARK)):
        for k, cz in enumerate((-36, -14)):
            cx = -148 + i * 16
            for dx in (-5, 5):
                for dz in (-5, 5):
                    s.box(cx + dx, (1, 8), cz + dz, "plant_column")
            for y in range(4):
                s.ring(cx, cz, 2 + y * 1.5, 6 + y, METAL, 1.6)
            s.tank(cx, cz, 6, 22, WHITE, band, top=WHITE, base=10)
            if k == 0:
                s.box(cx, (35, 37), cz, "fence_steel"), s.put(cx, 38, cz, "dye_red")
    s.gallery((-150, 34, -26), (-104, 34, -26), SKIN, "plant_window_band", w=3, h=3, leg=0)
    s.gallery((-104, 24, -26), (-86, 14, -26), SKIN, "plant_window_band", w=3, h=3, leg=0)
    for x in (-130, -112):
        s.box(x, (1, 33), (-26, -23), "plant_column")


def electrolyte(s):
    """电解液和溶剂罐区：四个罐、围堰、卸车鹤管。"""
    xs, zs = (-154, -112), (0, 28)
    s.box(xs, 0, zs, "cobble")
    for z in zs:
        s.box(xs, (1, 2), z, "concrete")
    for x in xs:
        s.box(x, (1, 2), zs, "concrete")
    for cx in (-144, -123):
        for cz in (7, 21):
            s.tank(cx, cz, 5, 11, WHITE, "dye_yellow", top=WHITE)
    s.pipe_rack((-118, 14), (-90, 14), 9, ["dye_yellow", "dye_blue", "copper_block"])


def electrode(s):
    """极片车间：长厂房，屋脊上一条排风总管和除湿机。"""
    xs, zs = (-86, -20), (-40, 4)
    s.hall(xs, zs, 18, wall="plant_wall", accent=BLUE, bay=11, bands=((14, 15),), base="concrete")
    openings(s, xs, zs[1])
    s.lights(xs, zs, 17, "vault_lamp_lit", (11, 10))
    # 窗里看得见的涂布线：长烘箱和两端的卷。
    s.box((-78, -30), (3, 7), (-8, -2), DARK)
    s.box((-78, -30), 5, -2, "hot_steel")
    for x in (-81, -27):
        for i in range(-3, 4):
            for j in range(-3, 4):
                if i * i + j * j <= 10:
                    s.box(x + i, 5 + j, (-8, -2), "copper_block")
    for x in (-82, -60, -38):
        dryer(s, x, -34, 20)
    s.box((-82, -26), (21, 23), (-16, -13), METAL)
    s.stack(-26, -46, 2, 44, "concrete", "dye_red")


def dry_room(s):
    """电芯装配：干燥房外壳全封闭，屋顶两排除湿机组。"""
    xs, zs = (-6, 58), (-44, 10)
    s.hall(xs, zs, 16, wall=WHITE, accent=BLUE, bay=8, bands=((4, 6),), base="concrete")
    openings(s, xs, zs[1], 11, 6, 7)
    s.lights(xs, zs, 15, "vault_lamp_lit", (10, 9))
    for x in (2, 22, 42):
        for z in (-38, -14):
            dryer(s, x, z, 18)
    for x in range(0, 56, 14):
        for dx in (0, 5):
            s.box((x + dx, x + dx + 2), (1, 5), (-6, 0), WHITE)
            s.box((x + dx, x + dx + 2), 4, 0, "vault_lamp_lit")
    s.gallery((-20, 8, -22), (-6, 8, -22), SKIN, "plant_window_band", w=4, h=4, leg=0)


def formation(s):
    """化成分容库：高库房，南面整面玻璃，里面一排排点着灯的化成架。"""
    xs, zs = (72, 128), (-46, 8)
    s.hall(xs, zs, 30, wall="plant_wall", accent="dye_red", bay=8, bands=((26, 27),), base="concrete")
    s.box((xs[0] + 2, xs[1] - 2), (2, 23), zs[1], "glass")
    for x in range(xs[0] + 2, xs[1], 8):
        s.box(x, (1, 24), zs[1], "plant_column")
    s.box(xs, 12, zs[1], "plant_column")
    for x in range(76, 126, 6):
        for y in range(3, 24, 4):
            s.box((x, x + 3), y, (-32, 2), METAL)
            for i in range(4):
                s.put(x + i, y + 1, 2, "dye_green" if (x + y + i) % 3 else "vault_lamp_lit")
                s.put(x + i, y + 2, 2, "copper_block")
        s.box((x + 1, x + 2), 26, (-30, 0), "vault_lamp_lit")
    s.vents((76, 122), (-42, 2), 32, (12, 14))
    s.gallery((58, 8, -22), (72, 8, -22), SKIN, "plant_window_band", w=4, h=4, leg=0)


def cabinet(s, x, z):
    """一台储能柜：白箱、蓝腰线、柜门缝和顶上的散热扇。"""
    s.box((x, x + 11), (1, 5), (z, z + 4), WHITE)
    s.box((x, x + 11), 3, z + 4, BLUE)
    for i in range(2, 12, 3):
        s.box(x + i, (1, 5), z + 4, DARK)
    for i in (2, 7):
        s.box((x + i, x + i + 2), 6, (z + 1, z + 3), "floor_grate")
    s.put(x + 11, 5, z + 4, "vault_lamp_lit")


def packing(s):
    """成组车间，卷帘门朝南；门外停着货车，东边码着储能柜。"""
    xs, zs = (76, 126), (14, 30)
    s.hall(xs, zs, 10, wall="plant_wall", accent=BLUE, bay=10, bands=((8, 8),), base="concrete")
    for x in (82, 98, 114):
        s.box((x, x + 7), (1, 6), zs[1], "floor_grate"), s.box((x - 1, x + 8), 7, zs[1], "dye_yellow")
    for x in (80, 104):
        for dx in (1, 8, 14):
            s.box((x + dx, x + dx + 1), (1, 1), (52, 56), DARK)
        cabinet(s, x, 52)
        s.box((x + 12, x + 16), (2, 6), (52, 56), "dye_yellow"), s.box(x + 16, (4, 5), (53, 55), "glass")
    for x in (146, 162 - 11):
        for z in (-48, -38, -28, -18, -8, 2, 12, 22):
            if x == 146 or z < 16:
                cabinet(s, x, z)


def substation(s):
    """配电站：化成耗电大，三台主变压器、母线门架和围栏。"""
    xs, zs = (60, 130), (-94, -66)
    s.box(xs, 0, zs, "cobble")
    for z in zs:
        s.box(xs, (1, 3), z, "fence_steel")
    for x in xs:
        s.box(x, (1, 3), zs, "fence_steel")
    for x in (68, 90, 112):
        s.box((x, x + 8), (1, 7), (-84, -76), DARK)
        for d in range(1, 8, 2):
            s.box((x - 1, x + 9), (2, 6), -84 + d, METAL)
        for i in (1, 4, 7):
            s.box(x + i, (8, 11), -80, "panel"), s.put(x + i, 12, -80, "copper_block")
    for x in (64, 86, 108, 128):
        s.box(x, (1, 16), -90, "plant_column"), s.box(x, (1, 16), -70, "plant_column")
        s.box(x, 16, (-90, -70), "plant_truss")
    for z in (-86, -80, -74):
        s.box((64, 128), 15, z, "copper_block")


def office(s):
    """办公和实验楼：三层带形窗，门前一排树。"""
    xs, zs = (-70, -14), (56, 76)
    s.hall(xs, zs, 14, wall=WHITE, accent=BLUE, bay=8, bands=((3, 4), (7, 8), (11, 12)), base="concrete")
    s.door(-44, zs[0], 5, 4)
    s.lights(xs, zs, 14, "vault_lamp_lit", (9, 7))
    s.vents((-66, -18), (58, 72), 16, (14, 8))
    for x in range(-68, -8, 9):
        s.tree(x, 51)
    for x in range(6, 60, 9):
        s.tree(x, 58), s.tree(x, 72)


def racks(s):
    s.pipe_rack((-90, 22), (60, 22), 9, ["dye_yellow", "copper_block", "panel", "dye_blue"])
    s.pipe_rack((-88, -52), (128, -52), 11, ["copper_block", "panel", "iron_block"])
    for x in (-52, 26, 100):
        s.box((x, x + 1), 15, (-52, -45), "copper_block"), s.box((x, x + 1), (12, 15), -52, "copper_block")


def main():
    s = Site()
    ground(s), racks(s)
    for part in (silos, electrolyte, electrode, dry_room, formation, packing, substation, office):
        part(s)
    s.view("overview", (-128, 78, 118), (0, 10, -20), 16.8)
    s.view("silos", (-112, 16, 30), (-134, 20, -24), 17.0)
    s.view("electrode", (-70, 20, 48), (-44, 10, -6), 17.2)
    s.view("formation", (60, 18, 46), (100, 14, 0), 18.2)
    s.view("cabinets", (178, 24, 40), (140, 4, -10), 16.6)
    s.view("night", (-96, 56, 108), (20, 10, -24), 19.3)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text("gen_campus_battery.py"), encoding="utf-8")
    print(out, len(s.cells), out.stat().st_size)


if __name__ == "__main__":
    main()
