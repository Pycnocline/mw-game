"""核电站样板厂区的外围：冷却塔与循环水泵房、开关站、办公楼、储罐和废料贮存场。"""

from gen_nuclear_plant_parts import (
    AIR, ASPHALT, COLD, COLUMN, HOT, PANEL, RAIL, STEEL, TRUSS, box, cooling_tower, disc, drum, gate, put,
    shell, tank, walls)


def water_side():
    for s in (-1, 1):
        cx = s * 97
        cooling_tower(cx, -56)
        x0, x1 = sorted((s * 82, s * 112))
        shell(x0, -18, x1, 4, 1, 10, ((5, 7),), pitch=6)
        gate(cx, 4, 2, 5)
        for dx in (-9, 0, 9):  # 循环水泵与冷热水总管
            drum(cx + dx - 2, cx + dx + 2, 3, -8, 2.2, COLD, HOT)
            for y in (3, 4):
                box(cx + dx, y, -34, cx + dx + 1, y, -18, COLD)
            box(cx + dx, 1, -26, cx + dx + 1, 2, -26, STEEL)
            put(cx + dx, 10, -8, PANEL)
        for z in (-12, -9):
            box(s * 79, 5, z, s * 81, 6, z + 1, COLD)
            box(s * 62, 5, z, s * 81, 6, z + 1, COLD)
        for x in (s * 64, s * 72, s * 78):
            box(x, 1, -13, x, 4, -13, STEEL)
            box(x, 1, -7, x, 4, -7, STEEL)
            box(x, 4, -13, x, 4, -7, STEEL)


def switchyard():
    box(-104, 0, 52, -20, 0, 74, ASPHALT)
    walls(-105, 1, 51, -19, 2, 75, RAIL)
    box(-64, 1, 51, -58, 2, 51, AIR)
    for x in range(-98, -24, 18):
        box(x, 1, 56, x + 5, 5, 60, "line_casing_t3")
        for dx in (-1, 6):
            box(x + dx, 2, 57, x + dx, 4, 59, STEEL)
        for dx in (0, 2, 4):
            box(x + dx, 6, 58, x + dx, 8, 58, "insulator")
            box(x + dx, 13, 53, x + dx, 13, 72, "cable_t5")
            box(x + dx, 9, 58, x + dx, 12, 58, "cable_t5")
        for z in (53, 72):
            for dx in (-3, 8):
                box(x + dx, 1, z, x + dx, 15, z, COLUMN)
            box(x - 3, 14, z, x + 8, 14, z, TRUSS)


def yard():
    shell(46, 56, 90, 70, 1, 17, ((4, 5), (8, 9), (12, 13)), pitch=4)
    gate(68, 56, 3, 5)
    shell(9, 66, 16, 74, 1, 5, ((3, 4),), pitch=7)
    gate(9, 70, 1, 3, along_x=False)
    for x in (20, 30):
        tank(x, 60, 4.4, 11)
    for x in range(-46, 47, 6):  # 乏燃料干式贮存场
        if abs(x) > 16:
            for z in (-80, -74):
                tank(x, z, 1.6, 5)
    for x in (-117, 117):
        for z in range(-20, 36, 9):
            box(x, 1, z, x, 4, z, "log_redwood")
            for y, r in ((4, 2.5), (5, 3), (6, 2.4), (7, 1.4)):
                disc(x, y, z, r, "leaves_redwood")
