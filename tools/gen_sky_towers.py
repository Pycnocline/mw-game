#!/usr/bin/env python3
"""双塔天桥造型：`python3 -B tools/gen_sky_towers.py [输出文件]`。

两座钢架塔架起四层长方台面，约 330 格高。塔中央是一列升降台：跳跃上行、潜行下行，
相邻两块之间不超过升降台的最大跨度（32 格），层间再加中继平台。上层台面遮天，
所以每层立灯杆、底面挂灯。数据格式与样板厂区相同，y=0 为地面那一层。
"""
import sys
from pathlib import Path

from campus_kit import Site

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/megastructure/sky_towers.txt"
HEIGHT = 300
# 两座塔的中心在 x = ±TOWER。
TOWER = 52
# 台面：（地板高度、x 向半宽、z 向半宽、x 向偏移）。
DECKS = ((56, 88, 52, 0), (128, 74, 44, -14), (200, 80, 40, 16), (272, 66, 34, -14))
# 升降台之间最多隔这么多格，与 `LIFT_MAX_SPAN` 一致。
SPAN = 32
LAMP = "vault_lamp_lit"


def stamp(s, sub, dx, dy, dz):
    for (x, y, z), key in sub.cells.items():
        s.cells[(x + dx, y + dy, z + dz)] = key


def house(s, x, y, z, roof="brick"):
    """9×7 的住屋：`x y z` 是西北角，`y` 为台面之上一层。门朝南。"""
    s.box((x, x + 8), (y, y + 3), (z, z + 6), "marble")
    s.box((x + 1, x + 7), (y, y + 3), (z + 1, z + 5), "air")
    for i in (x + 2, x + 6):
        s.box(i, (y + 1, y + 2), z, "glass"), s.box(i, (y + 1, y + 2), z + 6, "glass")
    s.box(x + 4, (y, y + 1), z + 6, "air")
    for k in range(4):
        s.box((x - 1, x + 9), y + 4 + k, (z - 1 + k, z + 7 - k), roof)
    s.put(x + 4, y + 3, z + 7, LAMP)


def hall(s, x, y, z, w, d, h, wall="plant_wall", accent="dye_yellow"):
    """厂房：`y` 为台面之上一层，南北各开两个门。"""
    sub = Site()
    sub.hall((0, w), (0, d), h, wall=wall, accent=accent, bay=6, bands=((3, 6),))
    for i in (3, w - 9):
        sub.door(i, 0, 5, 5), sub.door(i, d, 5, 5)
    sub.lights((0, w), (0, d), h)
    sub.vents((2, w - 1), (2, d - 1), h + 2)
    stamp(s, sub, x, y - 1, z)


def tree(s, x, floor, z):
    sub = Site()
    sub.tree(0, 0, 4)
    stamp(s, sub, x, floor, z)


def half_width(y):
    """塔腿离塔心的距离：下部外张。"""
    return round(9 + 11 * max(0, 1 - y / 90) ** 2)


def pylon(s, cx):
    for y in range(1, HEIGHT + 1):
        a = half_width(y)
        key = "dye_red" if (y // 24) % 2 == 0 else "panel"
        for dx in (-a, a):
            for dz in (-a, a):
                s.box((cx + dx, cx + dx + 1), y, (dz, dz + 1), key)
    for y in range(0, HEIGHT - 15, 16):
        a, b = half_width(y), half_width(y + 16)
        for d in (-1, 1):
            s.beam((cx - a, y + 1, d * a), (cx + b, y + 17, d * b), "plant_truss")
            s.beam((cx + a, y + 1, d * a), (cx - b, y + 17, d * b), "plant_truss")
            s.beam((cx + d * a, y + 1, -a), (cx + d * b, y + 17, b), "plant_truss")
            s.beam((cx + d * a, y + 1, a), (cx + d * b, y + 17, -b), "plant_truss")
            s.box((cx - b, cx + b), y + 17, d * b, "metal_block")
            s.box(cx + d * b, y + 17, (-b, b), "metal_block")
    s.box((cx - 11, cx + 11), HEIGHT + 1, (-11, 11), "plate_casing")
    s.box(cx, (HEIGHT + 2, HEIGHT + 30), 0, "metal_block")
    s.put(cx, HEIGHT + 31, 0, LAMP)


def deck(s, floor, hx, hz, off):
    xs, zs = (off - hx, off + hx), (-hz, hz)
    edge = []
    for x in range(xs[0], xs[1] + 1):
        for z in range(zs[0], zs[1] + 1):
            border = x in xs or z in zs
            seam = x % 16 == 0 or z % 16 == 0
            s.put(x, floor, z, "dye_yellow" if border else "plate_casing" if seam else "concrete")
            s.put(x, floor - 1, z, "metal_block")
            if border:
                edge.append((x, z))
    for z in (zs[0], 0, zs[1]):
        s.box(xs, floor - 7, z, "metal_block")
        for x in range(xs[0], xs[1] - 7, 8):
            s.beam((x, floor - 7, z), (x + 8, floor - 2, z), "plant_truss")
            s.beam((x, floor - 2, z), (x + 8, floor - 7, z), "plant_truss")
    for x in range(xs[0], xs[1] + 1, 16):
        s.box(x, (floor - 3, floor - 2), zs, "metal_block")
    for i, (x, z) in enumerate(sorted(edge)):
        s.put(x, floor + 1, z, "fence_steel")
        if (x * 3 + z * 5) % 23 == 0:
            s.put(x, floor + 2, z, "fence_steel"), s.put(x, floor + 3, z, LAMP)


def stays(s, floor, hx, hz, off):
    """从塔身斜拉到台面两端的钢索。"""
    top = min(floor + 38, HEIGHT)
    for x in (-TOWER, TOWER):
        for dz in (-10, 10):
            for side in (off - hx + 4, off + hx - 4):
                s.beam((x, top, dz), (side, floor, (hz - 2) * (1 if dz > 0 else -1)), "fence_steel")


def lift_floors():
    """装升降台的各层地板高度：地面、四层台面，和它们之间的中继。"""
    floors = [0]
    for top, *_ in DECKS:
        low = floors[-1]
        hops = -(-(top - low) // SPAN)
        floors += [low + round((top - low) * i / hops) for i in range(1, hops + 1)]
    return floors


def lift(s, cx):
    """塔中央的升降台列；每层清出脚下和头顶，台面层加顶棚，中继层加平台和护栏。"""
    decks = {floor for floor, *_ in DECKS} | {0}
    for floor in lift_floors():
        if floor in decks:
            s.box((cx - 4, cx + 4), floor, (-4, 4), "plate_casing")
            s.box((cx - 3, cx + 3), (floor + 1, floor + 4), (-3, 3), "air")
            for dx in (-3, 3):
                for dz in (-3, 3):
                    s.box(cx + dx, (floor + 1, floor + 4), dz, "plant_column")
            s.box((cx - 3, cx + 3), floor + 5, (-3, 3), "plant_roof")
        else:
            s.box((cx - 3, cx + 3), floor, (-3, 3), "catwalk_steel")
            s.box((cx - 2, cx + 2), (floor + 1, floor + 4), (-2, 2), "air")
            for d in (-3, 3):
                s.box((cx - 3, cx + 3), floor + 1, d, "fence_steel")
                s.box(cx + d, floor + 1, (-3, 3), "fence_steel")
        s.put(cx + 2, floor + 1, 2, LAMP)
        s.put(cx, floor + 1, 0, "lift_pad")


def furnish(s):
    """台面上的样板房屋和厂房，中间留大片空地给玩家自己盖。"""
    y = 57
    hall(s, -34, y, -46, 68, 28, 14)
    for x in (-24, 22):
        for k in range(1, 30):
            s.ring(x, -48, 3, y + k, "dye_red" if k > 22 and k % 4 < 2 else "concrete", 1.2)
    for x, z in ((-80, 24), (-36, 34), (-14, 34), (8, 34), (68, 30)):
        house(s, x, y, z)
    y = 129
    hall(s, -76, y, -34, 40, 26, 11, wall="plant_siding")
    for x, z in ((-30, 20), (-8, 26), (14, 20), (-20, -32), (6, -34)):
        house(s, x, y, z, "dye_blue")
    y = 201
    hall(s, -28, y, 10, 56, 24, 12, accent="dye_blue")
    for k in range(3):
        x = -24 + k * 22
        for d in range(6):
            s.ring(x, -22, 8, y + d, "panel", 1.5)
        s.dome(x, -22, 8, y + 6, "metal_block")
    y = 273
    hall(s, -44, y, -28, 44, 24, 12)
    for x, z in ((-62, 10), (-32, 14), (8, 10), (24, -22)):
        house(s, x, y, z)
    for floor, hx, hz, off in (DECKS[0], DECKS[3]):
        for x in range(off - hx + 8, off + hx - 8, 11):
            if abs(abs(x) - TOWER) > 14:
                tree(s, x, floor, hz - 6)


def lamps(s):
    """灯杆只立在空地上；台面底下挂灯照亮下一层。"""
    taken = set(s.cells)
    for floor, hx, hz, off in DECKS:
        for x in range(off - hx + 6, off + hx - 5, 12):
            for z in range(-hz + 6, hz - 5, 12):
                if all((x, floor + k, z) not in taken for k in range(1, 9)):
                    s.box(x, (floor + 1, floor + 3), z, "fence_steel")
                    s.put(x, floor + 4, z, LAMP)
        for x in range(off - hx + 3, off + hx - 2, 9):
            for z in range(-hz + 3, hz - 2, 9):
                if (x, floor - 2, z) not in taken:
                    s.put(x, floor - 2, z, LAMP)


def design():
    s = Site()
    for x in (-TOWER, TOWER):
        s.box((x - 24, x + 24), 0, (-24, 24), "concrete")
        pylon(s, x)
    for d in DECKS:
        deck(s, *d)
        stays(s, *d)
    furnish(s)
    # 塔顶吊臂和吊着的货笼。
    top = HEIGHT + 8
    s.box((-TOWER - 6, TOWER + 40), top, (-2, 2), "dye_yellow")
    s.box((-TOWER - 6, TOWER + 40), top + 4, 0, "dye_yellow")
    for x in range(-TOWER - 6, TOWER + 36, 8):
        s.beam((x, top, 0), (x + 4, top + 4, 0), "dye_yellow")
        s.beam((x + 4, top + 4, 0), (x + 8, top, 0), "dye_yellow")
    s.box(TOWER + 32, (HEIGHT - 22, top - 1), 0, "fence_steel")
    s.box((TOWER + 29, TOWER + 35), (HEIGHT - 30, HEIGHT - 23), (-3, 3), "dye_yellow")
    s.box((TOWER + 30, TOWER + 34), (HEIGHT - 29, HEIGHT - 24), (-2, 2), "air")
    lamps(s)
    for x in (-TOWER, TOWER):
        lift(s, x)
    # 机位只给出图用：眼睛、看向的点和时刻。
    s.view("overview", (90, 62, 290), (0, 140, 0), 15.0)
    s.view("top", (40, 285, 36), (-22, 277, -14), 14.0)
    return s


if __name__ == "__main__":
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    # 空气格只在盖掉别的东西时有用，新世界里本来就是空的。
    site = design()
    site.cells = {at: key for at, key in site.cells.items() if key != "air"}
    out.write_text(site.text("gen_sky_towers.py"), encoding="utf-8")
    print(f"{len(site.cells)} 格，最高 {max(y for _, y, _ in site.cells)}，{out.stat().st_size // 1024} KB")
