"""净水厂区的厂外部分：露天二沉池、环形曝气沟、消化罐、焚烧发电间、排水渠和办公楼；由 gen_campus_water.py 调用。"""
import math

from campus_car_yard import BLUE, DARK, LAMP, PAVE, WHITE
from campus_hall import CABLE, PIPE, pipe

TEAL, IRON = "dye_cyan", "iron_block"
RAIL, WALK = "catwalk_rail_steel", "catwalk_steel"
# 焚烧炉控制器：炉体从这里往南三格，架高一格，灰从炉底落进管道。
FURNACE = (62, 3, -78)
LINER = "incinerator_large_liner_t3"


def pond(s, cx, cz, r, way):
    """露天二沉池：混凝土圆池，水面与池沿差一格，一座带栏杆的刮泥桥从池心伸到池沿；`way` 是桥朝哪边。"""
    s.disc(cx, cz, r + 1, (-3, 0), PAVE), s.disc(cx, cz, r - 1, (-2, 1), "water")
    s.ring(cx, cz, r, (0, 2), "concrete"), s.ring(cx, cz, r - 3, 1, WHITE)
    s.disc(cx, cz, 2, (-2, 2), "concrete"), s.box((cx - 1, cx + 1), 3, (cz - 1, cz + 1), WALK), s.box(cx, 4, cz, IRON)
    dx, dz = way
    for i in range(2, r + 2):
        for side in (-1, 0, 1):
            x, z = cx + dx * i + dz * side, cz + dz * i + dx * side
            s.put(x, 3, z, WALK)
            if side:
                s.put(x, 4, z, RAIL)
    s.put(cx + dx * (r + 1), 4, cz + dz * (r + 1), IRON)


def ditch(s, x0, z0):
    """环形曝气沟：四条水道首尾相接，横跨的走道上立着一排电机。"""
    x1, z1 = x0 + 62, z0 + 25
    s.box((x0, x1), (-3, 2), (z0, z1), "concrete"), s.box((x0 + 1, x1 - 1), (-2, 1), (z0 + 1, z1 - 1), "water"), s.box((x0 + 1, x1 - 1), 2, (z0 + 1, z1 - 1), "air")
    for n in (1, 2, 3):
        s.box((x0 + 7, x1 - 7), (-2, 2), z0 + 6 * n + 1, "concrete")
    for x in range(x0 + 10, x1 - 6, 14):
        s.box((x, x + 2), 3, (z0, z1), WALK), s.box((x, x + 2), 4, z0, RAIL), s.box((x, x + 2), 4, z1, RAIL)
        for n in range(4):
            z = z0 + 4 + 6 * n
            s.box(x + 1, (4, 5), z, TEAL), s.put(x + 1, 6, z, WHITE), s.box((x + 3, x + 4), 1, (z - 1, z + 1), WHITE)


def digesters(s, cx, cz):
    """三只蛋形消化罐，顶上一条走道连着，旁边是楼梯塔。"""
    for n in range(3):
        x = cx + 22 * n
        for y in range(0, 25):
            t = y / 24
            r = 9.2 * math.sin(math.pi * min(1, .16 + .84 * t) ** .82) + (1.6 if t < .5 else 0)
            if r >= 1:
                s.disc(x, cz, r, y + 1, WHITE if y % 8 else TEAL)
        s.box((x - 2, x + 2), 25, (cz - 2, cz + 2), WALK), s.box(x, (26, 27), cz, IRON)
    s.box((cx, cx + 44), 25, (cz - 1, cz + 1), WALK)
    for z in (cz - 2, cz + 2):
        s.box((cx - 2, cx + 46), 26, z, RAIL)
    s.box((cx + 49, cx + 53), (1, 27), (cz - 2, cz + 2), "plant_glass")
    for x in (cx + 49, cx + 53):
        for z in (cz - 2, cz + 2):
            s.box(x, (1, 28), z, DARK)
    s.box((cx + 49, cx + 53), 28, (cz - 2, cz + 2), WHITE), s.box((cx + 46, cx + 49), 25, (cz - 1, cz + 1), WALK)


def burner(s, hall):
    """焚烧发电间：净水厂房压出的泥饼顺着管道进大型焚烧炉，电存进电池，灰落进柜子。炉子是真的。"""
    x, y, z = FURNACE
    xs, zs = (x - 12, x + 14), (z - 8, z + 12)
    s.box(xs, 0, zs, "concrete")
    for a in xs:
        for b in zs:
            s.box(a, (1, 14), b, "plant_column")
    s.box(xs, 15, zs, "plant_roof"), s.box((xs[0] + 3, xs[1] - 3), 15, (zs[0] + 3, zs[1] - 3), "glass")
    s.box(xs, (1, 14), zs[1], "plant_wall"), s.box(xs, 14, zs[0], TEAL), s.box(xs[0], 14, zs, TEAL), s.box(xs[1], 14, zs, TEAL)
    s.box((x - 1, x + 1), (y - 1, y + 1), (z, z + 2), LINER), s.box(x, (y + 2, y + 4), z + 2, LINER)
    s.put(x, y, z, "incinerator_large_controller_t3"), s.put(x, y - 1, z + 1, "port_item_out"), s.put(x + 1, y, z + 1, "port_energy_t3")
    for a in (x - 1, x + 1):
        for b in (z, z + 2):
            s.put(a, 1, b, "plant_column")
    # 灰：炉底下来往北走两格进柜。
    for b in (z + 1, z, z - 1, z - 2):
        s.put(x, 1, b, PIPE)
    s.put(x, 1, z - 3, "drawer_1"), s.arrows.append(((x, 1, z - 1), (x, 1, z - 2)))
    s.box((x + 2, x + 4), y, z + 1, CABLE)
    s.box((x + 5, x + 6), (1, 3), (z, z + 2), "battery_t3")
    # 烟气处理塔和烟囱只是造型。
    s.tank(x + 10, z + 4, 3, 9, WHITE, TEAL), s.stack(x + 4, z + 22, 3, 52, WHITE)
    door = hall.xs[1]
    pipe(s, [(door, 1, -66), (door + 8, 1, -66), (door + 8, 1, z + 1), (x - 4, 1, z + 1), (x - 4, y, z + 1), (x - 1, y, z + 1)])
    hall.used.add(("east", -66))


def outfall(s):
    """处理好的水从排水渠流进河里。"""
    s.box((-150, 150), (-5, 0), (62, 96), PAVE), s.box((-150, 150), (-4, 0), (66, 96), "water")
    s.box((-4, 4), (-3, 0), (14, 65), "concrete"), s.box((-2, 2), (-2, 0), (14, 66), "water")
    for z in (22, 40, 58):
        s.box((-5, 5), 1, (z, z + 2), WALK), s.box(-5, 2, (z, z + 2), RAIL), s.box(5, 2, (z, z + 2), RAIL)
    s.box((-6, 6), (1, 4), (12, 14), WHITE), s.box((-4, 4), (1, 3), 14, "plant_glass"), s.box((-6, 6), 5, (12, 14), BLUE)


def office(s, x0, z0):
    """玻璃办公楼和化验室，门前一排树。"""
    x1, z1 = x0 + 30, z0 + 14
    for y in (0, 5, 10):
        s.box((x0, x1), y, (z0, z1), WHITE)
        if y < 10:
            s.box((x0 + 1, x1 - 1), (y + 1, y + 4), (z0 + 1, z1 - 1), "plant_glass"), s.box((x0 + 2, x1 - 2), (y + 1, y + 4), (z0 + 2, z1 - 2), "air")
            s.box((x0 + 4, x1 - 4), y + 4, (z0 + 5, z0 + 6), LAMP)
    s.box((x0 + 4, x1 - 4), 11, (z0 + 3, z1 - 3), "grass"), s.box((x0, x1), 10, z1 + 1, TEAL)
    for x in range(x0, x1 + 1, 6):
        s.tree(x, z1 + 6, 5)
