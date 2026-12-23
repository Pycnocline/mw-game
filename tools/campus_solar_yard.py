"""光伏厂区的厂外部分：地面电站、电池方阵、追日塔、光伏车棚、沙堆场和办公楼；由 gen_campus_solar.py 调用。"""
import math

from campus_car_yard import BLUE, DARK, PAVE, WHITE
from campus_hall import CABLE
from campus_solar_halls import PANEL
from campus_water_yard import office as glass_office

BATTERY = "battery_t3"
RAIL, WALK = "catwalk_rail_steel", "catwalk_steel"


def trunk(s, points):
    """贴着柱子和地面走的总缆。"""
    for a, b in zip(points, points[1:]):
        n = max(abs(q - p) for p, q in zip(a, b))
        for i in range(n + 1):
            s.put(*(p + (q - p) * i // n for p, q in zip(a, b)), CABLE)


def field(s, xs, zs):
    """地面电站：一道道三格宽的矮脊架在墩子上，每道只有脊下一根电缆，东头汇进同一根总缆。"""
    s.box(xs, 0, zs, "grass")
    for z in range(zs[0] + 2, zs[1] - 1, 6):
        for d, up in ((-1, 2), (0, 3), (1, 2)):
            s.box((xs[0], xs[1] - 1), up, z + d, PANEL)
        s.box((xs[0], xs[1]), 2, z, CABLE)
        for x in range(xs[0] + 2, xs[1], 8):
            s.box(x, 1, (z - 1, z + 1), DARK)
    s.box(xs[1], 2, (zs[0] + 2, zs[1] - 2), CABLE)


def batteries(s, x0, z0, rows=4, cols=5):
    """电池方阵：每排一根电缆从电池柜正中穿过，四面各贴一块电池，白色外框。厂房屋顶和地面电站的电都存在这里。"""
    s.box((x0 - 3, x0 + 4 * cols + 1), 0, (z0 - 3, z0 + 6 * rows - 1), PAVE)
    for r in range(rows):
        z = z0 + 6 * r
        for c in range(cols):
            xs = (x0 + 4 * c, x0 + 4 * c + 2)
            s.box(xs, (1, 3), (z, z + 2), WHITE)
            for y, d in ((2, 0), (2, 2), (1, 1), (3, 1)):
                s.box(xs, y, z + d, BATTERY)
        s.box((x0 - 1, x0 + 4 * cols - 2), 2, z + 1, CABLE)
    s.box(x0 - 1, 2, (z0 - 1, z0 + 6 * rows - 5), CABLE)


def tracker(s, cx, cz, r=15, h=17):
    """追日塔：白色立柱托着一面斜着朝南的大圆盘，盘面拼满光伏板，边上一圈蓝。只是造型。"""
    s.disc(cx, cz, 7, 0, PAVE), s.disc(cx, cz, 4, 1, WHITE), s.disc(cx, cz, 2, (1, h - 1), WHITE)
    for dx in range(-r - 1, r + 2):
        for dz in range(-r - 1, r + 2):
            d = math.hypot(dx, dz)
            if d > r + .5:
                continue
            y = h + round(-dz * .55)
            rim = d > r - 1
            s.put(cx + dx, y, cz + dz, BLUE if rim else WHITE)
            if not rim:
                s.put(cx + dx, y + 1, cz + dz, PANEL)
    s.ring(cx, cz, 4, 2, RAIL)


def carport(s, x0, z0, bays=6):
    """光伏车棚：两排车位，棚顶也是光伏板。"""
    x1 = x0 + 6 * bays
    s.box((x0, x1), 0, (z0, z0 + 14), "cooled_basalt")
    for n in range(bays + 1):
        s.box(x0 + 6 * n, 0, (z0, z0 + 5), WHITE), s.box(x0 + 6 * n, 0, (z0 + 9, z0 + 14), WHITE)
        s.box(x0 + 6 * n, (1, 4), z0 + 7, "plant_column")
    s.box((x0 - 1, x1 + 1), 5, (z0, z0 + 14), WHITE), s.box((x0, x1), 6, (z0 + 1, z0 + 13), PANEL)
    for x in range(x0 + 3, x1, 12):
        s.stand("car", x, 1, z0 + 2)


def sand_yard(s, x0, z0):
    """沙堆场：三面矮墙里的沙堆，和一条架空的上料廊。"""
    for n in range(3):
        z = z0 + 16 * n
        s.box((x0, x0 + 18), 0, (z, z + 14), PAVE)
        s.box((x0, x0 + 18), (1, 4), z, "concrete"), s.box((x0, x0 + 18), (1, 4), z + 14, "concrete"), s.box(x0, (1, 4), (z, z + 14), "concrete")
        for y in range(1, 6):
            s.disc(x0 + 9, z + 7, 6.5 - y * 1.2, y, "sand")
    s.box((x0 + 21, x0 + 23), 8, (z0, z0 + 46), WALK)
    for x in (x0 + 21, x0 + 23):
        s.box(x, 9, (z0, z0 + 46), RAIL)
        for z in range(z0, z0 + 47, 15):
            s.box(x, (1, 7), z, "plant_column")


def office(s, x0, z0):
    """玻璃办公楼，屋顶也铺光伏板。"""
    glass_office(s, x0, z0)
    s.box((x0 + 4, x0 + 26), 12, (z0 + 3, z0 + 11), PANEL)
