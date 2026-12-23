"""汽车厂区的厂外部分：设计中心和展厅、立体车库、停车场、试车场、绿化；由 gen_campus_car.py 调用。"""
import math

WHITE, BLUE = "plant_housing", "dye_blue"
LAMP, ROOF, PAVE, LEAF = "vault_lamp_lit", "plant_roof", "concrete", "leaves"
DARK = "plate_casing"


def office(s):
    """设计中心：弧形玻璃楼，东头一座圆形展厅，展台上放着一辆新车。"""
    for x in range(84, 179):
        for z in range(10, 50):
            a, r = math.degrees(math.atan2((z - 46) / .6, x - 140)) % 360, math.hypot(x - 140, (z - 46) / .6)
            if not (202 <= a <= 338 and 40 <= r <= 54):
                continue
            edge = r < 41.5 or r > 52.5 or a < 203.5 or a > 336.5
            for y in range(1, 16):
                key = "plant_wall" if y % 5 == 0 else "glass" if edge else "air"
                s.put(x, y, z, "plant_column" if edge and y % 5 and int(a / 6) * 6 + 1 > a else key)
                if not edge and y % 5 == 4 and x % 5 == 0 and z % 4 == 0:
                    s.put(x, y, z, LAMP)
            s.put(x, 0, z, "cleanroom_panel"), s.put(x, 16, z, ROOF)
    cx, cz = 140, 34
    s.disc(cx, cz, 15, 0, "cleanroom_panel"), s.disc(cx, cz, 13, (1, 11), "air")
    s.ring(cx, cz, 14, (1, 10), "glass"), s.ring(cx, cz, 14, 1, DARK)
    for a in range(0, 360, 30):
        s.box(round(cx + 14 * math.cos(math.radians(a))), (1, 10), round(cz + 14 * math.sin(math.radians(a))), "plant_column")
    s.disc(cx, cz, 16, 11, ROOF), s.ring(cx, cz, 16, 12, BLUE), s.disc(cx, cz, 5, 11, "glass")
    s.ring(cx, cz, 10, 10, LAMP)
    s.disc(cx, cz, 8, 1, DARK), s.ring(cx, cz, 8, 1, LAMP)
    s.stand("car", cx, 2, cz)


def towers(s):
    """两座圆形玻璃立体车库：每层四辆新车，围着中间的升降井，层边一圈灯。"""
    for cx in (118, 162):
        cz = -55
        s.disc(cx, cz, 17, 0, "cleanroom_panel")
        for floor in range(6):
            y = 1 + floor * 8
            s.disc(cx, cz, 15, y, "plant_wall"), s.ring(cx, cz, 16, y, BLUE)
            s.ring(cx, cz, 15, y + 1, LAMP), s.disc(cx, cz, 14, (y + 1, y + 7), "air")
            s.ring(cx, cz, 16, (y + 1, y + 7), "glass")
            for dx in (-4, 4):
                for dz in (-8, 8):
                    s.stand("car", cx + dx, y + 1, cz + dz)
        s.box(cx, (1, 52), cz, "plant_column")
        for a in range(0, 360, 45):
            x, z = round(cx + 16 * math.cos(math.radians(a))), round(cz + 16 * math.sin(math.radians(a)))
            s.box(x, (1, 49), z, "plant_column")
        s.disc(cx, cz, 17, 49, ROOF), s.ring(cx, cz, 17, 50, BLUE), s.disc(cx, cz, 5, (50, 53), WHITE)


def parking(s):
    """成品车停车场：两大片，中间留车道，灯架成排。"""
    xs, zs = (-168, 168), (66, 104)
    s.box(xs, 0, zs, PAVE)
    for row, z in enumerate((76, 95)):
        for i, x in enumerate(range(xs[0] + 8, xs[1] - 4, 10)):
            s.box(x - 5, 0, (z - 7, z + 7), "plant_wall")
            kind = "truck" if i % 11 in (7, 8) and row else "digger" if i % 11 == 10 and row else "car"
            if (i * 7 + row * 3) % 9:
                s.stand(kind, x, 1, z)
    for x in range(xs[0] + 13, xs[1], 40):
        s.box(x, (1, 11), 85, "plant_column"), s.box((x - 3, x + 3), 12, 85, "plant_truss")
        s.box((x - 3, x - 2), 11, 85, LAMP), s.box((x + 2, x + 3), 11, 85, LAMP)


def track(s):
    """环形试车跑道：两头半圆，外圈抬高；中间是操控场，终点有门架和看台。"""
    cx, cz, half, r, wide = 0, 148, 118, 34, 11
    for x in range(-170, 171):
        for z in range(cz - r - 3, cz + r + 4):
            d = math.hypot(max(0, abs(x - cx) - half), z - cz)
            if r - wide < d <= r:
                line = d > r - 1 or d <= r - wide + 1
                dash = abs(d - (r - wide / 2)) < .6 and (x + z) % 9 < 5
                bank = max(0, int((d - r + wide - 3) / 3)) if abs(x - cx) > half + 12 else 0
                if bank:
                    s.box(x, (0, bank), z, ROOF)
                s.put(x, bank, z, "plant_wall" if line or dash else ROOF)
            elif r < d <= r + 1.2:
                s.box(x, (1, 4 if abs(x - cx) > half + 12 else 1), z, "dye_red" if (x + z) // 4 % 2 else "plant_wall")
    s.disc(-60, cz, 17, 0, ROOF), s.ring(-60, cz, 15, 0, "plant_wall"), s.ring(-60, cz, 8, 0, "plant_wall")
    for x in range(-20, 70, 9):
        s.put(x, 1, cz + (4 if x // 9 % 2 else -4), "dye_red")
    s.box((-26, 78), 0, (cz - 12, cz + 12), ROOF)
    for x in range(-18, 74, 9):
        s.box(x, (1, 2), cz + (5 if x // 9 % 2 else -5), "dye_red")
    z0, z1 = cz - r - 1, cz - r + wide + 1
    for z in (z0, z1):
        s.box(20, (1, 9), z, "plant_column")
    s.box((20, 21), (10, 12), (z0, z1), BLUE), s.box(20, 9, (z0 + 1, z1 - 1), LAMP)
    for i in range(6):
        s.box((30, 74), (1, 1 + i), z1 + 1 + i, PAVE), s.box((30, 74), 2 + i, z1 + 1 + i, BLUE if i % 2 else "plant_wall")
    s.box((28, 76), 13, (z1 + 1, z1 + 9), ROOF)
    for x in (28, 44, 60, 76):
        s.box(x, (1, 12), z1 + 8, "plant_column")
    for what, x, z in (("car", -90, cz - r + 5), ("car", -30, cz + 2), ("truck", -60, cz), ("car", 60, cz + r - 6)):
        s.stand(what, x, 1, z)


def greens(s):
    """路边和跑道周围的树。"""
    for x in range(-176, 178, 14):
        s.tree(x, 110, 5 + x % 3, LEAF)
    for z in range(116, 184, 13):
        s.tree(-173, z, 6, LEAF), s.tree(173, z, 6, LEAF)
    for x in range(104, 176, 12):
        s.tree(x, 51, 4, LEAF, r=2)
