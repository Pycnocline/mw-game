"""港口厂区的零件：港池、岸边、调度棚、集装箱堆场和轮胎吊、集卡、调度塔、灯塔、仓库；由 gen_campus_port.py 调用。

两岸的东西用同一套画法：`Shore` 把“离岸多远”换成实际坐标，南岸就是北岸转半圈。
"""
from campus_car_yard import BLUE, DARK, LAMP, PAVE, WHITE

RED, YELLOW, GREEN, ORANGE = "dye_red", "dye_yellow", "dye_green", "dye_orange"
RAIL, DECK, POST = "catwalk_rail_steel", "plate_casing", "fence_steel"
# 港池范围；水面与地面齐平，池底离地四格，船吃水三格。
WATER_X, WATER_Z, BED = (-130, 150), (22, 206), -4
BOXES = (RED, BLUE, ORANGE, GREEN, WHITE, YELLOW)
# 集装箱长宽高，和船上的箱子一样大。
LONG, WIDE, TALL = 6, 3, 3


class Shore:
    """一侧的岸：`x` 是沿岸位置，`d` 是从岸桥正面往内陆退几格（负数朝水面）。"""

    def __init__(self, s, south):
        self.s, self.south = s, south
        self.edge = 228 if south else 0

    def at(self, x, d):
        return (-x, self.edge + d) if self.south else (x, -d)

    def box(self, xs, ys, ds, key):
        span = lambda v: (v, v) if isinstance(v, int) else v
        a, b = (self.at(x, d) for x, d in zip(span(xs), span(ds)))
        self.s.box(tuple(sorted((a[0], b[0]))), ys, tuple(sorted((a[1], b[1]))), key)

    def put(self, x, y, d, key):
        x, z = self.at(x, d)
        self.s.put(x, y, z, key)

    def crane(self, x):
        x, z = self.at(x, 0)
        self.s.stand("quay_crane_t4:south" if self.south else "quay_crane_t4", x, 1, z)


def basin(s):
    """港池、岸壁、护舷和系船柱，东西两头是防波堤。"""
    (x0, x1), (z0, z1) = WATER_X, WATER_Z
    s.box((x0 - 3, x1 + 3), (BED - 1, 0), (z0 - 1, z1 + 1), PAVE)
    s.box((x0, x1), (BED, 0), (z0, z1), "water")
    for z, way in ((z0, -1), (z1, 1)):
        s.box((x0, x1), 0, z + way, YELLOW)
        for x in range(x0 + 6, x1, 12):
            s.box(x, (1, 2), z + 2 * way, DARK)
    for x in (x0 - 2, x1 + 2):
        s.box((x - 1, x + 1), (1, 2), (z0, z1), "stone")
        for z in range(z0 + 3, z1, 7):
            s.box((x - 1, x + 1), 3, (z, z + 2), "stone")


def container(shore, x, y, d, n):
    """一只集装箱，西边是箱门。"""
    key = BOXES[n % len(BOXES)]
    shore.box((x, x + LONG - 1), (y, y + TALL - 1), (d, d + WIDE - 1), key)
    shore.box(x, (y, y + TALL - 1), d + 1, DARK if key == WHITE else WHITE)


def stacks(shore, left, d, bays, rows=5):
    """一片堆场：每列高低不一，中间留出轮胎吊的轨道。返回东头。"""
    for bay in range(bays):
        for row in range(rows):
            seed = (bay * 7 + row * 5 + bay * row * 3 + left) % 11
            for level in range((4, 3, 4, 2, 3, 4, 1, 3, 2, 4, 3)[seed]):
                container(shore, left + bay * (LONG + 1), 1 + level * TALL, d + row * (WIDE + 1), seed + level * 5 + row)
    return left + bays * (LONG + 1) - 2


def yard_crane(shore, x, d, rows=5, load=11):
    """跨着一片堆场的轮胎吊，正吊着一只箱子。"""
    a, b, top = d - 4, d + rows * (WIDE + 1) + 1, 19
    for k in (a, b):
        for i in (0, 7):
            shore.box((x + i, x + i + 1), (3, top), k, YELLOW)
            shore.box((x + i - 1, x + i + 2), (1, 2), k, DARK)
        shore.box((x, x + 8), 3, k, YELLOW), shore.box((x, x + 8), top, k, YELLOW)
    for i in (0, 7):
        shore.box((x + i, x + i + 1), (top, top + 1), (a, b), YELLOW)
    mid = d + (WIDE + 1) * 2
    shore.box((x + 1, x + 7), top + 2, (mid - 1, mid + 3), DARK), shore.box((x + 3, x + 5), (top - 3, top - 1), (mid + 4, mid + 6), "glass")
    for i in (2, 6):
        shore.box(x + i, (load + TALL + 1, top + 1), mid + 1, POST)
    shore.box((x + 1, x + LONG), load + TALL, (mid, mid + 2), YELLOW)
    container(shore, x + 1, load, mid, x)


def truck(shore, x, d, n):
    """一辆拉着箱子的集卡，车头朝东。"""
    shore.box((x, x + LONG + 3), 1, (d, d + 2), DARK)
    container(shore, x, 2, d, n)
    shore.box((x + LONG + 1, x + LONG + 3), (1, 4), (d, d + 2), (WHITE, BLUE, ORANGE)[n % 3])
    shore.box(x + LONG + 3, 3, (d, d + 2), "glass"), shore.box((x + LONG + 1, x + LONG + 2), 1, (d, d + 2), DARK)


def quay(shore, cranes, east, west):
    """岸边：铺面、岸桥轨道、集卡车道和一排岸桥。"""
    shore.box((west, east), 0, (-21, 14), PAVE)
    for d in (-3, -19):
        shore.box((west, east), 0, d, DARK)
    for d in (-6, -11, -16):
        for x in range(west + 2, east - 3, 8):
            shore.box((x, x + 3), 0, d, WHITE)
    for x in cranes:
        shore.crane(x)
    for x in range(west + 10, east, 30):
        shore.box(x, (1, 13), 12, POST), shore.box((x - 1, x + 1), 14, 12, LAMP)


def desk(shore, x, d, goods=()):
    """调度棚：调度台、货柜和一来一回两条管。柜里的货装船运走，运到的货进同一只柜，再装下一船。"""
    at = lambda i, k, y=1: (lambda p: (p[0], y, p[1]))(shore.at(x + i, d + k))
    s = shore.s
    shore.box((x - 11, x + 6), 0, (d - 4, d + 8), DECK)
    for i in (-11, 6):
        for k in (-4, 8):
            shore.box(x + i, (1, 6), d + k, "plant_column")
    shore.box((x - 12, x + 7), 7, (d - 5, d + 9), WHITE), shore.box((x - 12, x + 7), 7, (d - 5, d - 5), BLUE)
    for i in (-8, -2, 3):
        shore.put(x + i, 6, d + 1, LAMP)
        shore.put(x + i, 7, d + 1, BLUE)
    shore.box((x - 11, x + 6), (1, 5), d + 8, "glass")
    store = (-6, 4)
    out = [(i, 0) for i in range(-1, -7, -1)] + [(-6, k) for k in (1, 2, 3)]
    back = [(i, 4) for i in range(-5, 1)] + [(0, k) for k in (3, 2, 1)]
    for path in (out, back):
        for i, k in path:
            s.put(*at(i, k), "pipe_t4")
        s.arrows.append((at(*path[0]), at(*path[1])))
    s.put(*at(*store), "drawer_4")
    s.put(*at(1, 0), "cable_t4"), s.put(*at(2, 0), "creative_source")
    spot = at(0, 0)
    s.stand("dock_office_t4" + (":south" if not shore.south else ""), *spot)
    s.routes.append((spot, 1))
    s.goods += [(at(*store), item, n) for item, n in goods]
    return at(*store)


def tower(s, x, z):
    """港口调度塔：细塔身，顶上一圈斜玻璃的瞭望层。"""
    s.hall((x - 12, x + 12), (z - 8, z + 8), 8, wall=WHITE, accent=BLUE, bay=6, bands=((2, 6),), glass="glass")
    s.door(x - 2, z + 8, 4, 4), s.lights((x - 12, x + 12), (z - 8, z + 8), 8)
    s.box((x - 4, x + 4), (10, 36), (z - 4, z + 4), WHITE)
    for y in range(13, 35, 4):
        s.box((x - 2, x + 2), (y, y + 1), z + 4, "glass"), s.box((x - 2, x + 2), (y, y + 1), z - 4, "glass")
    for n, y in enumerate(range(37, 43)):
        r = 6 + n // 2
        s.box((x - r, x + r), y, (z - r, z + r), WHITE if n in (0, 5) else "glass")
        s.box((x - r + 1, x + r - 1), y, (z - r + 1, z + r - 1), DECK if n == 0 else "air" if n < 5 else WHITE)
    s.box((x - 9, x + 9), 43, (z - 9, z + 9), BLUE)
    s.box((x - 8, x + 8), 44, (z - 8, z + 8), WHITE), s.box(x, (45, 54), z, POST), s.put(x, 55, z, LAMP)
    s.box((x - 3, x + 3), 42, (z - 3, z + 3), LAMP)


def lighthouse(s, x, z):
    """防波堤头上的红白灯塔。"""
    s.box((x - 5, x + 5), (0, 3), (z - 5, z + 5), "stone")
    for y in range(4, 26):
        s.disc(x, z, 3 if y < 14 else 2, y, RED if (y // 4) % 2 else WHITE)
    s.disc(x, z, 4, 26, DARK), s.ring(x, z, 4, 27, RAIL)
    s.box((x - 1, x + 1), (27, 29), (z - 1, z + 1), LAMP)
    for i in (-2, 2):
        s.box(x + i, (27, 29), z + i, POST), s.box(x + i, (27, 29), z - i, POST)
    s.disc(x, z, 3, 30, RED), s.disc(x, z, 1, 31, RED)


def warehouse(shore, xs, ds, tone=BLUE):
    """拆装箱仓库：一排卸货门，门前停着集卡。"""
    s = shore.s
    a, b = shore.at(xs[0], ds[0]), shore.at(xs[1], ds[1])
    box = tuple(sorted((a[0], b[0]))), tuple(sorted((a[1], b[1])))
    s.hall(*box, 12, accent=tone, bay=9, bands=((8, 10),))
    s.trusses(*box, 12), s.lights(*box, 11, step=(9, 7)), s.vents((box[0][0] + 6, box[0][1] - 4), (box[1][0] + 6, box[1][1] - 4), 14, step=(18, 12))
    for n, x in enumerate(range(xs[0] + 5, xs[1] - 6, 9)):
        shore.box((x, x + 4), (1, 5), ds[0], "door_shutter" if n % 3 else "air"), shore.box((x - 1, x + 5), 6, (ds[0] - 2, ds[0] - 1), tone)
    for x in range(xs[0] + 6, xs[1] - 8, 10):
        for d in range(ds[0] + 8, ds[1] - 4, 6):
            shore.box((x, x + 4), (1, 2 + (x + d) % 4), (d, d + 2), "planks")
