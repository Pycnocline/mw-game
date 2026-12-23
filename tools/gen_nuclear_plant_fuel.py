"""核电站厂区里的燃料厂房：夹在两座反应堆大楼之间，一口乏燃料水池给两座大堆芯共用。

水池照 mw-structure 的 `power_plants/basin.rs` 摆，尺寸和口位要和那份一致；侧墙就用两座大楼的外墙。
南门外是露天的干式贮存场，照 `power_plants/dry_store.rs` 摆，水池凉透的燃料棒沿管道过去。
"""

from gen_nuclear_plant_parts import (
    AIR, BASE, BLUE, COLUMN, CONCRETE, GLASS, GRATE, HOT, PANEL, RAIL, ROOF, STEEL, TRIM, TRUSS, WALL,
    box, put, sealed_gate)

ITEM_PIPE = "pipe_t3"
CASING, RIM = "fission_core_casing_t3", "shell_t6"
WIDE, NORTH, SOUTH, TOP = 9, -46, -14, 14  # 室内半宽、两头的墙、屋顶高度
FRONT, RIM_Y = -36, 1  # 水池控制器的 z 与池沿
WATER_TOP = -4  # 水没过格架两格
STORE = -10  # 干式贮存场控制器的 z


def at(x, y, z):
    """水池朝北摆，坐标相对控制器。"""
    return x, RIM_Y + y, FRONT + z


def basin():
    """水池本体，加上水罐。返回收料口外的两格，给两座堆芯各接一条物料管。"""
    for x in range(-6, 7):
        for z in range(11):
            put(*at(x, -9, z), CASING)
            rim = abs(x) == 6 or z in (0, 10)
            for y in range(-8, 1):
                fill = "water" if RIM_Y + y <= WATER_TOP else AIR
                put(*at(x, y, z), (RIM if y == 0 else CASING) if rim else fill)
    for y in (-8, -7):
        for z in (2, 4, 6, 8):
            for x in (-4, -3, -2, -1, 1, 2, 3, 4):
                put(*at(x, y, z), "pool_core_grid_t6")
    for x in (-5, 5):  # 池壁灯
        for z in (1, 9):
            for y in (-6, -4, -2):
                put(*at(x, y, z), BLUE)
    put(*at(0, 0, 0), "fuel_basin_controller_t6")
    put(*at(-6, 0, 5), "port_item_in")
    put(*at(6, 0, 5), "port_item_out")
    put(*at(-6, 0, 8), "basin_cooling_pump_t6")
    put(*at(6, 0, 8), "basin_hoist_t6")
    for x in (-2, 2):
        put(*at(x, 0, 10), "port_fluid_in_t7")
    put(*at(2, 0, 11), "fluid_pipe_t7")
    put(*at(2, 0, 12), "mass_tank_t3")
    return at(-7, 0, 5), at(-6, 1, 5)


def fuel_hall():
    """两头的墙、屋顶和换料吊车。"""
    box(-WIDE, 0, NORTH, WIDE, 0, SOUTH, CONCRETE)
    for z in (NORTH, SOUTH):
        box(-WIDE, 1, z, WIDE, TOP - 1, z, WALL)
        box(-WIDE, 1, z, WIDE, 2, z, CONCRETE)
        box(-WIDE, 8, z, WIDE, 11, z, GLASS)
        for x in (-WIDE, -5, 5, WIDE):
            box(x, 1, z, x, TOP - 1, z, TRIM)
        sealed_gate(0, z, 2, 5)
    box(-WIDE, TOP, NORTH, WIDE, TOP, SOUTH, ROOF)
    box(-3, TOP, NORTH + 4, 3, TOP, SOUTH - 4, GLASS)
    for z in range(NORTH + 2, SOUTH - 1, 7):
        box(-WIDE, TOP - 1, z, WIDE, TOP - 1, z, TRUSS)
        for x in (-WIDE, WIDE):
            box(x, 1, z, x, TOP - 2, z, COLUMN)
            put(x - (x > 0) + (x < 0), TOP - 1, z + 3, PANEL)
    for x in (-8, 8):  # 吊车轨道，中间的桥停在水池上方
        box(x, 10, NORTH + 1, x, 10, SOUTH - 1, STEEL)
    for z in (-34, -33):
        box(-8, 11, z, 8, 11, z, HOT)
    box(2, 9, -34, 3, 10, -33, STEEL)
    box(2, 3, -34, 2, 8, -34, RAIL)
    box(-5, 1, -36, -1, 1, -36, RIM)
    for x in (-5, 5):  # 池子北边的踏步，站上去能看清池底
        box(x, 1, -38, x, 1, -37, BASE)
    box(-4, 1, -37, 4, 1, -37, GRATE)


def dry_store():
    """露天的干式贮存场：台子上四排储运桶。余热发的电充进后面两台电池，陈化燃料棒进抽屉柜。"""
    box(-8, 0, -13, 8, 0, 1, CONCRETE)
    box(-4, 0, STORE, 4, 0, STORE + 8, RIM)
    for x in (-3, -1, 1, 3):
        for z in (1, 3, 5, 7):
            box(x, 1, STORE + z, x, 3, STORE + z, "spent_rod_cask")
    put(0, 1, STORE, "dry_store_controller_t6")
    put(-4, 1, STORE, "port_item_in")
    put(4, 1, STORE, "port_item_out")
    put(0, 1, STORE + 8, "cask_crane_t6")
    put(5, 1, STORE, ITEM_PIPE)
    put(6, 1, STORE, "drawer_1")
    for x in (-2, 2):
        put(x, 1, STORE + 8, "port_energy_t3")
        put(x, 1, STORE + 9, "cable_t3")
        put(x, 1, STORE + 10, "battery_t3")
    for x in (-8, 8):
        for z in (STORE - 2, STORE + 4, STORE + 10):
            box(x, 1, z, x, 3, z, RAIL)
            put(x, 4, z, PANEL)


def spent_lines(targets):
    """两座大堆芯的退料口各走一条物料管到水池，水池再走一条到干式贮存场。

    起点是出料口外的一格：左边的池朝南，右边的朝北。
    """
    starts = ((-38, 1, -41), (38, 1, -21))
    lines = [("spent", a, b, ITEM_PIPE) for a, b in zip(starts, targets, strict=True)]
    return [*lines, ("cooled", at(7, 0, 5), (-4, 1, STORE - 1), ITEM_PIPE)], []
