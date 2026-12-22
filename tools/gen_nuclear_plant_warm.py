"""核电站样板的余热利用：右边机组的一级低压缸接上冷水，烧出的温水穿过南墙，送进厂房外的玻璃温室。"""

from gen_nuclear_plant_parts import BASE, GLASS, GRATE, PANEL, STEEL, TRIM, box, gate, put, walls
from gen_nuclear_plant_pipes import BIG_PIPE
from gen_nuclear_plant_units import AXIS_Y, AXIS_Z, CONTROL_X

STAGE = CONTROL_X - 30  # 中间那级低压缸的 x
COLD = (STAGE, AXIS_Y, AXIS_Z - 4)  # 机组朝东，冷水口在北侧，温水口在南侧
WARM = (STAGE, AXIS_Y, AXIS_Z + 4)
X0, X1, Z0, Z1, HIGH = 36, 44, 52, 70, 6  # 玻璃温室
PORT = (40, 2, 61)  # 一个流体入口，四面贴着四座温室
CROPS = ("crop_wheat_s4", "crop_wheat_s4", "crop_wheat_s3", "crop_wheat_s4")  # 快熟的麦子，高矮错落


def glasshouse():
    box(X0, 0, Z0, X1, 0, Z1, BASE)
    walls(X0, 1, Z0, X1, 1, Z1, BASE)
    walls(X0, 2, Z0, X1, HIGH - 1, Z1, GLASS)
    for i in range(3):  # 屋顶两边低、中间高
        for x0, x1 in ((X0 + i, X0 + i), (X1 - i, X1 - i)):
            box(x0, HIGH + i, Z0, x1, HIGH + i, Z1, GLASS)
        if i:
            for z in (Z0, Z1):
                box(X0 + i, HIGH, z, X1 - i, HIGH + i, z, GLASS)
    box(X0 + 3, HIGH + 2, Z0, X1 - 3, HIGH + 2, Z1, GLASS)
    for z in range(Z0, Z1 + 1, 6):
        for x in (X0, X1):
            box(x, 1, z, x, HIGH, z, STEEL)
    gate(40, Z0, 1, 3)
    for x in (37, 38, 42, 43):  # 两侧的种植床
        box(x, 1, Z0 + 2, x, 1, Z1 - 1, "farmland")
        for z in range(Z0 + 2, Z1):
            put(x, 2, z, CROPS[(x * 3 + z * 5) % 4])
    for z in (Z0 + 4, Z1 - 4):
        put(40, HIGH + 1, z, PANEL)
    x, y, z = PORT
    box(x - 1, 1, z - 1, x + 1, 1, z + 1, GRATE)
    put(*PORT, "port_fluid_in_t7")
    for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        put(x + dx, y, z + dz, "greenhouse_t4")
    put(x, HIGH + 2, z, TRIM)  # 温水管从屋脊的套管里下来


def warm_loop():
    """返回要布的管和水罐短管，格式同 `gen_nuclear_plant_pipes.big_loop`。"""
    x, y, z = COLD
    put(*COLD, "port_fluid_in_t7")
    put(*WARM, "port_fluid_out_t7")
    tank = (x, y, z - 2)
    put(*tank, "mass_tank_t3")
    box(x, 1, z - 2, x, y - 1, z - 2, STEEL)
    stub = (tank, (x, y, z - 1), COLD, BIG_PIPE)
    goal = (PORT[0], PORT[1] + 1, PORT[2])
    return [("warm", (WARM[0], WARM[1], WARM[2] + 1), goal, BIG_PIPE)], [stub]
