#!/usr/bin/env python3
"""生成核电站样板厂区的方块数据 client/showcase/data/nuclear_plant.txt。

原点在厂区中央的地面，y=0 是地面那层；北是 -z。厂区从南到北：道路与开关站、汽机厂房、
两座反应堆大楼、排气塔和冷却塔。只在改造型时手动运行：`python3 -B tools/gen_nuclear_plant.py`。
每行是一段沿 x 的连续格：`y z 起点 长度 方块`。堆芯与小汽轮机照 mw-structure 里的蓝图摆。
"""

import math
from pathlib import Path

from gen_nuclear_plant_parts import (
    AIR, BASE, BLUE, GLASS, GRATE, HOT, PANEL, RAIL, ROOF, STEEL, TRIM, WALL,
    box, cells, disc, drum, gate, lamp_post, lattice_stack, put, shell, stairs, walls)
from gen_nuclear_plant_pipes import connect
from gen_nuclear_plant_yard import switchyard, water_side, yard

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/nuclear_plant.txt"
PIPES = OUT.with_name("nuclear_plant_pipes.txt")
UNITS = (-36, 36)  # 两座反应堆大楼的中心 x
CORES = ((-19, -45), (13, -45), (-19, -17), (13, -17))  # 每座楼里四座堆芯的西北角（相对楼中心）
# 堆芯井布局：棋盘式的 13 根燃料棒互不相邻，每根 12 热/秒，共 156；6 块散热片吸走 60，余下 96 热/秒
# 交给蒸汽口（上限 100），出 192 毫升/秒蒸汽，刚好喂一台铁叶轮汽轮机。
# 出力：四角和两侧中间 6 根各贴 1 块慢化块（25），其余 7 根各贴 2 块（30），合计 360 单位/秒。
WELL = ("RMRMR", "SRSRS", "RMRMR", "SRSRS", "RMRMR")
WELL_BLOCKS = {"R": "fission_fuel_rod", "M": "fission_moderator", "S": "fission_heat_sink"}
FED = (-60, -50, -30, -20, 20, 30, 50, 60)  # 接着堆芯蒸汽的八台，另外四台备用
TURBINES = [x for x in range(-70, 71, 10) if abs(x) > 16]


def ground():
    box(-122, 0, 40, 122, 0, 48, ROOF)
    for x in (-68, 68):
        box(x - 3, 0, -92, x + 3, 0, 40, ROOF)
    box(-122, 0, -92, 122, 0, -86, ROOF)
    box(-4, 0, 48, 4, 0, 78, ROOF)
    for x in range(-120, 121, 8):
        box(x, 0, 44, x + 2, 0, 44, TRIM)
    box(-64, 0, -84, 64, 0, 39, "stone")
    for x in range(-116, 117, 16):
        lamp_post(x, 39)
        lamp_post(x, 49)
    walls(-126, 1, -96, 126, 2, 80, RAIL)
    box(-4, 1, 80, 4, 2, 80, AIR)


def turbine_hall():
    shell(-78, 2, 78, 37, 1, 24, ((4, 9), (16, 19)))
    for x in range(-70, 71, 14):  # 采光顶与通风帽
        box(x, 25, 5, x + 3, 25, 34, GLASS)
        box(x + 6, 26, 17, x + 9, 27, 22, STEEL)
    for x in range(-78, 79, 8):  # 屋架
        for z in (3, 36):
            box(x, 1, z, x, 23, z, STEEL)
        box(x, 23, 3, x, 23, 36, STEEL)
        for z in (9, 19, 29):
            put(x, 22, z, PANEL)
    for z in (4, 5, 34, 35):  # 两侧走道
        box(-77, 11, z, 77, 11, z, GRATE)
    for z in (6, 33):
        box(-77, 12, z, 77, 12, z, RAIL)
    for x in range(-74, 75, 6):
        for z in (4, 35):
            put(x, 10, z, PANEL)
    stairs(-60, 34, 1, 11, -1)
    stairs(60, 34, 1, 11, 1)
    for x in (-40, 0, 40):
        gate(x, 37, 3, 7)
    for x in (-78, 78):
        gate(x, 30, 2, 6, along_x=False)
    for x in (-30, 44):  # 天车
        box(x, 20, 4, x + 2, 20, 35, HOT)
        box(x, 18, 22, x + 2, 19, 25, STEEL)
        box(x + 1, 14, 24, x + 1, 17, 24, RAIL)


def grand_train(x0, s):
    """大机组：高压缸、三级低压缸、发电机与励磁机，长 58 格，`s` 是朝向。"""
    def d(a, b, r, block, ends=STEEL):
        drum(*sorted((x0 + s * a, x0 + s * b)), 6, 24, r, block, ends)
    box(x0, 1, 20, x0 + s * 58, 2, 28, BASE)
    box(x0, 3, 21, x0 + s * 58, 3, 27, WALL)
    d(0, 58, 1.2, HOT, HOT)
    d(2, 8, 3.2, "line_casing_t5")
    for a in (11, 21, 31):
        d(a, a + 7, 4.4, TRIM)
        for k in (2, 5):
            d(a + k, a + k, 4.8, STEEL)
        for k in (3, 4):  # 观察窗，里面是发光的叶轮
            for z in (20, 28):
                box(x0 + s * (a + k), 5, z, x0 + s * (a + k), 7, z, GLASS)
                put(x0 + s * (a + k), 6, z + (1 if z == 20 else -1), BLUE)
        box(x0 + s * (a + 2), 11, 24, x0 + s * (a + 5), 12, 24, HOT)
    d(41, 52, 3.6, "line_casing_t5", HOT)
    d(54, 56, 2.2, STEEL)
    box(x0 + s * 5, 13, 24, x0 + s * 35, 13, 24, HOT)  # 跨接汽管
    box(x0 + s * 5, 9, 24, x0 + s * 5, 13, 24, HOT)


def real_turbines():
    """一排真正能运转的汽轮机，汽从头顶总管下来。"""
    box(-74, 9, 14, -14, 9, 14, HOT)
    box(14, 9, 14, 74, 9, 14, HOT)
    for x in TURBINES:
        box(x - 2, 1, 7, x + 2, 1, 14, BASE)
        box(x - 1, 2, 8, x + 1, 4, 13, "shell_t3")
        put(x, 3, 13, "turbine_controller_t3")
        put(x, 3, 8, "turbine_steam_inlet_t3")
        put(x, 2, 10, "turbine_condensate_outlet_t3")
        for side in (x - 1, x + 1):
            put(side, 3, 10, "port_energy_t3")
        box(x, 3, 7, x, 9, 7, HOT)
        box(x, 9, 7, x, 9, 14, HOT)


def control_room():
    """悬在厅中间的主控室：整面屏墙，三面玻璃看着机组。"""
    box(-13, 10, 5, 13, 10, 16, STEEL)
    box(-13, 17, 5, 13, 17, 16, ROOF)
    box(-13, 11, 5, 13, 16, 16, AIR)
    walls(-13, 11, 5, 13, 16, 16, GLASS)
    box(-13, 11, 5, 13, 16, 5, STEEL)
    box(-13, 11, 4, 13, 16, 4, AIR)
    for x in range(-12, 13):
        for y in (12, 13, 14, 15):
            put(x, y, 5, "remote_window" if y < 14 or abs(x) < 7 else "resolver_status_panel")
    box(-12, 10, 6, 12, 10, 15, TRIM)
    for x in (-8, 0, 8):
        box(x - 2, 11, 10, x + 2, 11, 10, "line_casing_t5")
    for x in range(-10, 11, 5):
        put(x, 17, 9, PANEL)
        put(x, 17, 13, PANEL)
    for x in (-13, 13):
        box(x, 11, 7, x, 13, 8, AIR)
        box(x, 1, 16, x, 9, 16, STEEL)


def reactor_pool(cx, cz):
    """中央竖井水池：二十格深，池底堆芯发蓝光。"""
    for y in range(-22, 1):
        disc(cx, y, cz, 10.4, TRIM, 8.6)
        disc(cx, y, cz, 8.6, "water")
    disc(cx, -23, cz, 10.4, TRIM)
    for y in (-22, -21, -20, -19):
        disc(cx, y, cz, 4.6, BLUE if y % 2 else STEEL)
    for k in range(12):
        a = math.radians(30 * k)
        x, z = round(cx + 8.3 * math.cos(a)), round(cz + 8.3 * math.sin(a))
        for y in range(-20, 0, 1):
            put(x, y, z, BLUE)
    disc(cx, 1, cz, 10.4, STEEL, 9.4)
    disc(cx, 2, cz, 10.4, RAIL, 9.4)
    disc(cx, 0, cz, 12.4, PANEL, 11.4)
    box(cx - 12, 4, cz - 1, cx + 12, 4, cz + 1, GRATE)  # 换料桥
    for z in (cz - 1, cz + 1):
        box(cx - 12, 5, z, cx + 12, 5, z, RAIL)
    for x in (cx - 12, cx + 12):
        box(x, 1, cz - 1, x, 3, cz + 1, STEEL)
    for i in range(4):
        box(cx - 16 + i, 1 + i, cz, cx - 16 + i, 1 + i, cz, BASE)
        box(cx + 16 - i, 1 + i, cz, cx + 16 - i, 1 + i, cz, BASE)
    box(cx, -8, cz, cx, 25, cz, STEEL)
    box(cx - 1, 6, cz - 1, cx + 1, 8, cz + 1, HOT)


def fission_core(x, z):
    """现有的裂变堆芯多方块，七乘七，抬在一层台座上。"""
    box(x - 1, 0, z - 1, x + 7, 0, z + 7, PANEL)
    box(x, 0, z, x + 6, 0, z + 6, WALL)
    box(x, 1, z, x + 6, 1, z + 6, "fission_core_casing_t3")
    walls(x, 2, z, x + 6, 3, z + 6, "fission_core_casing_t3")
    for i in range(1, 6):
        for j in range(1, 6):
            put(x + i, 2, z + j, WELL_BLOCKS[WELL[j - 1][i - 1]])
    for i in (0, 6):
        for j in (0, 6):
            put(x + i, 4, z + j, "fission_core_casing_t3")
    put(x + 3, 2, z, "fission_core_controller_t3")
    for i in (0, 6):
        put(x + i, 2, z + 3, "port_energy_t3")
        for dz in (2, 4):
            put(x + i, 2, z + dz, "shell_window")


def reactor_building(cx):
    x0, x1, z0, z1, cz = cx - 26, cx + 26, -54, -8, -31
    shell(x0, z0, x1, z1, 1, 20, ((13, 15),), pitch=13)
    shell(x0 + 7, z0 + 6, x1 - 7, z1 - 6, 22, 33, ((26, 29),), pitch=6)
    box(x0 + 8, 21, z0 + 7, x1 - 8, 22, z1 - 7, AIR)
    disc(cx, 34, cz, 12.4, GLASS)
    for y in range(35, 40):  # 顶上的圆形天窗塔
        disc(cx, y, cz, 13.4, HOT if y == 39 else (TRIM if y % 2 else GLASS), 12.2)
    disc(cx, 40, cz, 13.4, ROOF, 9)
    disc(cx, 40, cz, 9, GLASS)
    for dx in (-22, 19):  # 四角楼梯间与通风塔
        for z in (z0 + 1, z1 - 4):
            shell(cx + dx, z, cx + dx + 3, z + 3, 22, 27, pitch=3)
    reactor_pool(cx, cz)
    for dx, z in CORES:
        fission_core(cx + dx, z)
    for z, r in ((z0 + 2, z0 + 4), (z1 - 2, z1 - 4)):  # 环廊
        box(x0 + 1, 11, min(z, r), x1 - 1, 11, max(z, r), GRATE)
        box(x0 + 1, 12, r, x1 - 1, 12, r, RAIL)
    stairs(x1 - 13, z1 - 2, 1, 11, 1)
    stairs(x0 + 13, z0 + 1, 1, 11, -1)
    box(x0 + 8, 24, cz - 3, x1 - 8, 24, cz - 2, HOT)  # 环吊
    box(x0 + 8, 24, cz + 2, x1 - 8, 24, cz + 3, HOT)
    for x in range(x0 + 4, x1 - 2, 9):
        for z in (z0 + 3, z1 - 3):
            put(x, 20, z, PANEL)
            put(x, 10, z, PANEL)
    for z in range(z0 + 6, z1 - 4, 8):
        for x in (x0 + 1, x1 - 1):
            box(x, 5, z, x, 6, z, PANEL)
            put(x, 18, z, PANEL)
    for x in range(x0 + 9, x1 - 8, 6):
        for z in (z0 + 7, z1 - 7):
            put(x, 31, z, PANEL)
    gate(cx, z1, 4, 9)
    gate(cx, 2, 4, 9)
    for x in (cx - 18, cx - 12, cx + 12, cx + 18):  # 主蒸汽管跨到汽机厂房
        for dy in (0, 1):
            box(x, 17 + dy, z1 - 6, x + 1, 17 + dy, 3, HOT)
        box(x - 1, 1, -3, x - 1, 16, -3, STEEL)
        box(x + 2, 1, -3, x + 2, 16, -3, STEEL)
        box(x - 1, 16, -3, x + 2, 16, -3, STEEL)


def write():
    """空气格不写：样板建在平地上，本来就是空的。"""
    rows = sorted((y, z, x, key) for (x, y, z), key in cells.items() if key != AIR)
    out = []
    for y, z, x, key in rows:
        last = out[-1] if out else None
        if last and last[:2] == [y, z] and last[4] == key and last[2] + last[3] == x:
            last[3] += 1
        else:
            out.append([y, z, x, 1, key])
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("".join(" ".join(map(str, r)) + "\n" for r in out), encoding="utf-8")
    return len(rows)


def main():
    ground()
    turbine_hall()
    real_turbines()
    grand_train(-8, -1)
    grand_train(8, 1)
    control_room()
    for cx in UNITS:
        reactor_building(cx)
    lattice_stack(0, -68, 104)
    water_side()
    switchyard()
    yard()
    corners = sorted((cx + dx, z) for cx in UNITS for dx, z in CORES)
    pipes = connect(corners, FED)
    PIPES.write_text("".join(
        f"{kind} {' '.join(map(str, a + b))}\n" for kind, a, b, _ in pipes), encoding="utf-8")
    print([n for *_, n in pipes])
    print(write())


if __name__ == "__main__":
    main()
