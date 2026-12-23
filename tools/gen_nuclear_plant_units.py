"""核电站厂区里的两种大设备：中央水池里的池式大堆芯、汽机厂房里的整机汽轮机组。

格子照 mw-structure 的 `power_plants/pool.rs` 与 `grand_turbine.rs` 摆，尺寸和口位要和那两份一致；
池边栏杆、跨池走道、跨接汽管、机座这些不属于结构，只是造型。两座机组左右对称，`s` 是 -1（左）或 1（右）。
"""

from gen_nuclear_plant_parts import (
    AIR, BASE, BLUE, GRATE, HOT, PANEL, RAIL, STEEL, TRIM, box, disc, put)

SHELL, WINDOW, CASING = "shell_t6", "shell_window", "fission_core_casing_t3"
POOL_Z, RIM_Y = -31, 1  # 池中心与池沿
DEEP = 15  # 池沿到池底的层数
WATER_TOP = -2  # 水面在池沿下两格，功率越高水面透出的蓝光越亮
SIDES = (-3, -1, 1, 3)
AXIS_Y, AXIS_Z = 6, 24  # 机组轴线
CONTROL_X = 63  # 机组控制器离厂区中线多远，进汽端朝着中线
# 各段起止、半宽、切角，同 grand_turbine.rs 的 PARTS。
PARTS = ((0, 2, 1, 2), (3, 14, 3, 5), (15, 16, 1, 2), (17, 23, 4, 6), (24, 26, 2, 3), (27, 33, 4, 6),
         (34, 36, 2, 3), (37, 43, 4, 6), (44, 46, 2, 3), (47, 53, 3, 5))
LOW_PRESSURE = (17, 27, 37)
DRAINS = (18, 22, 28, 32)  # 六个冷凝水出口位里用上的四个
# 单独放的部件：方块、相对轴线的高度、沿机组的位置。
PART_SLOTS = (("turbine_hp_casing_t6", 3, 50), ("turbine_generator_t6", 3, 9), ("turbine_exciter_t6", 1, 1),
              *(("turbine_lp_casing_t6", 4, z) for z in (20, 30, 40)))
ENERGY = (6, 11)  # 两个能量口，都开在朝南墙的一侧
INLETS = ((-2, 0), (0, -2), (0, 2), (2, 0))  # 进汽口相对轴线的 (y, z)


def pool(cx, s):
    """返回每个蒸汽口、进水口和水罐的位置。右边机组的池朝北，左边的朝南，蒸汽口都朝厂区中线。"""
    def at(x, y, z):
        return cx + s * x, RIM_Y + y, POOL_Z + s * z

    floor = 1 - DEEP
    for x in range(-9, 10):
        for z in range(-9, 10):
            r2 = x * x + z * z
            if r2 > 92:
                continue
            put(*at(x, floor, z), CASING)
            for y in range(floor + 1, 1):
                if r2 > 74:
                    put(*at(x, y, z), CASING if y < 0 else SHELL)
                else:
                    put(*at(x, y, z), "water" if y <= WATER_TOP else AIR)
            if abs(x) <= 4 and abs(z) <= 4 and abs(x) + abs(z) <= 6:
                for y in range(floor + 1, floor + 4):
                    put(*at(x, y, z), "pool_core_grid_t6" if abs(x) + abs(z) > 1 else CASING)
    put(*at(0, 0, -9), "pool_core_controller_t6")
    # 单独放的部件，位置同 mw-structure 的 `power_plants/parts.rs`。
    put(*at(5, 0, -8), "pool_rod_drive_t6")
    put(*at(-5, 0, 8), "pool_refueler_t6")
    put(*at(-2, 0, 9), "port_item_in")
    put(*at(2, 0, 9), "port_item_out")
    for z in SIDES:
        put(*at(-9, 0, z), "fission_steam_port_t3")
        put(*at(9, 0, z), "port_fluid_in_t7")
        put(*at(11, 0, z), "mass_tank_t3")
    # 池壁上四列灯，照亮水下。
    for x, z in ((-6, -6), (6, -6), (-6, 6), (6, 6)):
        for y in range(floor + 4, -1, 2):
            put(*at(x, y, z), BLUE)
    disc(cx, 0, POOL_Z, 12.4, PANEL, 11.4)
    # 走道沿 z 跨过水池，池沿上会转的换料桥由画面画，从走道下面过。
    box(cx - 1, 5, POOL_Z - 12, cx + 1, 5, POOL_Z + 12, GRATE)
    for x in (cx - 1, cx + 1):
        box(x, 6, POOL_Z - 12, x, 6, POOL_Z + 12, RAIL)
        for z in (POOL_Z - 12, POOL_Z + 12):
            box(x, 1, z, x, 4, z, STEEL)
    for i in range(5):
        box(cx, 1 + i, POOL_Z - 17 + i, cx, 1 + i, POOL_Z - 17 + i, BASE)
        box(cx, 1 + i, POOL_Z + 17 - i, cx, 1 + i, POOL_Z + 17 - i, BASE)
    return ([at(-9, 0, z) for z in SIDES], [at(9, 0, z) for z in SIDES], [at(11, 0, z) for z in SIDES])


def grand_turbine(s):
    """返回进汽口与冷凝水出口的位置。"""
    def at(z, y, side):
        return s * (CONTROL_X - z), AXIS_Y + y, AXIS_Z + side

    def solid(z, y, side):
        return any(a <= z <= b and max(abs(y), abs(side)) <= half and abs(y) + abs(side) <= cut
                   for a, b, half, cut in PARTS)

    for x in range(CONTROL_X - 53, CONTROL_X + 1):  # 机座：轴线正下方留出一条沟走冷凝水管
        for side in (-4, -3, 3, 4):
            put(s * x, 1, AXIS_Z + side, BASE)
    for a, b, half, _ in PARTS:
        if half in (3, 4):
            for z in (a + 1, b - 1):
                for side in (-2, 2):
                    box(*at(z, 1 - AXIS_Y, side), *at(z, -half - (half == 3), side), STEEL)
    for z in range(54):
        for y in range(-4, 5):
            for side in range(-4, 5):
                if not solid(z, y, side):
                    continue
                near = ((z - 1, y, side), (z + 1, y, side), (z, y - 1, side), (z, y + 1, side),
                        (z, y, side - 1), (z, y, side + 1))
                if all(solid(*p) for p in near):
                    continue  # 里面空着，主轴和叶轮由画面按真实转速画
                stage = any(a + 1 <= z <= a + 5 for a in LOW_PRESSURE)
                glass = stage and abs(side) == 4
                put(*at(z, y, side), WINDOW if glass else SHELL)
    put(*at(0, 0, 0), "grand_turbine_controller_t6")
    inlets = [at(53, y, side) for y, side in INLETS]
    drains = [at(z, -4, 0) for z in DRAINS]
    for p in inlets:
        put(*p, "turbine_steam_inlet_t3")
    for p in drains:
        put(*p, "turbine_condensate_outlet_t3")
    for z in ENERGY:
        put(*at(z, 0, 3), "port_energy_t6")
    for name, y, z in PART_SLOTS:
        put(*at(z, y, 0), name)
    box(*at(20, 7, -2), *at(50, 7, -2), HOT)  # 跨接汽管，从高压缸顶上连到三级低压缸，让开缸顶的部件
    for z, low in ((20, 5), (30, 5), (40, 5), (50, 4)):
        box(*at(z, low, -2), *at(z, 6, -2), HOT)
    for z in (15, 25, 45):
        box(*at(z, 1 - AXIS_Y, 0), *at(z, -3 if z != 15 else -2, 0), TRIM)
    return inlets, drains


def storage(s):
    """机组旁的储能阵列：发的电先存在这里，没有人用电时机组和大堆芯也不必马上停。

    阵列沿南墙躺着，控制器在东端，八节单元朝西伸；两个能量口各接机组的一个发电口，两条电缆互不相连。
    """
    xs = sorted(s * (CONTROL_X - z) for z in ENERGY)
    y, z = 2, AXIS_Z + 8
    east, west = xs[1], xs[1] - 8
    for x in range(west - 1, east + 1):
        for dy, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            if x >= west:
                put(x, y + dy, z + dz, "structure_shell_t6")
        put(x, y, z, "array_cell_t6" if west <= x < east else "structure_shell_t6")
    put(east, y, z, "storage_array_controller")
    for x in xs:
        put(x, y, z - 1, "energy_port_t6_w2")
        box(x, y, AXIS_Z + 4, x, AXIS_Y, AXIS_Z + 4, "cable_t6")
        box(x, y, AXIS_Z + 4, x, y, z - 2, "cable_t6")
