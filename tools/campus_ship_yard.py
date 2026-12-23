"""造船厂区的厂外部分：港池和码头、露天干船坞和跨坞龙门吊、分段堆场、钢板堆场、靠泊的大船、办公楼；由 gen_campus_ship.py 调用。"""
from campus_car_yard import BLUE, DARK, LAMP, PAVE, WHITE

RED, IRON, YELLOW = "dye_red", "iron_block", "dye_yellow"
RAIL, DECK = "catwalk_rail_steel", "plate_casing"
# 港池水面与地面齐平，池底离地七格；船坞也挖到这么深。
BED = -7
BASIN = ((-150, 150), (30, 120))
# 露天船坞：中线、半宽、北头和坞门。
DOCK_X, DOCK_HALF, DOCK_NORTH, GATE = 108, 13, -78, 30


def basin(s):
    """港池：水、混凝土岸壁、护舷和系船柱。"""
    (x0, x1), (z0, z1) = BASIN
    s.box((x0 - 2, x1 + 2), (BED - 1, 0), (z0 - 2, z1 + 2), PAVE)
    s.box((x0, x1), (BED, 0), (z0, z1), "water")
    for x in range(x0 + 6, x1, 12):
        if abs(x - DOCK_X) > DOCK_HALF + 2:
            s.box(x, (1, 2), z0 - 2, DARK), s.box((x, x + 1), (-2, 0), z0, DARK)
    for x in range(x0 + 4, x1, 24):
        if abs(x - DOCK_X) > DOCK_HALF + 6:
            s.lamp(x, z0 - 5, 9)


def width(t, half):
    """离船头 `t`（0 到 1）处的半宽：船头尖，船身直，船尾略收。"""
    return half * min(1, (t / .28) ** .6) * (1 if t < .85 else 1 - (t - .85) * 1.4)


def hull(s, cx, z0, length, half, keel, deck, until=1.0, planked=lambda t, y: True):
    """船头朝北的船壳，`until` 之后的一段还没装；`planked` 说哪一段哪一层已经上了外板，没上的露出肋骨。"""
    line = keel + (deck - keel) // 2
    for i in range(int(length * until)):
        t, z = (i + .5) / length, z0 + i
        for y in range(keel, deck + 1):
            flare = .62 + .38 * min(1, (y - keel + 1) / 4)
            w = round(width(min(1, t + .03 * (y - keel) / max(1, deck - keel)), half) * flare)
            skin = RED if y <= line else WHITE if y < deck else BLUE
            if y == keel:
                s.box((cx - w, cx + w), y, z, skin)
                continue
            rib = i % 4 == 0
            if planked(t, y) or rib:
                for x in {cx - w, cx + w}:
                    s.put(x, y, z, skin if planked(t, y) else IRON)
                if i < 3 or i == length - 1:
                    s.box((cx - w, cx + w), y, z, skin)
    return line


def frigate(s, cx, z0):
    """靠泊舾装的成品大船：货舱、桅杆、五层上建和烟囱。"""
    length, half, keel, deck = 74, 9, -5, 5
    hull(s, cx, z0, length, half, keel, deck)
    for i in range(3, length - 1):
        w = round(width((i + .5) / length, half)) - 1
        s.box((cx - w, cx + w), deck - 1, z0 + i, DECK)
        if i % 2 == 0:
            for x in (cx - w - 1, cx + w + 1):
                s.put(x, deck + 1, z0 + i, RAIL)
    for i in (16, 29, 42):
        s.box((cx - 5, cx + 5), deck, (z0 + i, z0 + i + 8), YELLOW), s.box((cx - 4, cx + 4), deck, (z0 + i + 1, z0 + i + 7), IRON)
        s.box(cx, (deck, deck + 13), z0 + i - 2, "fence_steel"), s.box((cx - 4, cx + 4), deck + 10, z0 + i - 2, YELLOW)
    a, b = z0 + 54, z0 + 68
    for n in range(4):
        y = deck + 4 * n
        s.box((cx - 7 + n, cx + 7 - n), (y, y + 3), (a + n, b - n), WHITE), s.box((cx - 6 + n, cx + 6 - n), (y + 1, y + 2), a + n, "glass")
        for x in (cx - 7 + n, cx + 7 - n):
            s.box(x, y + 2, (a + n + 1, b - n - 1), "glass")
        s.box((cx - 8 + n, cx + 8 - n), y + 3, (a + n - 1, b - n), DARK)
    top = deck + 16
    s.box((cx - 9, cx + 9), (top, top + 3), (a + 4, a + 8), WHITE), s.box((cx - 9, cx + 9), (top + 1, top + 2), a + 4, "glass"), s.box((cx - 9, cx + 9), top + 4, (a + 3, a + 9), RED)
    s.box((cx - 2, cx + 2), (top, top + 8), (a + 10, b - 1), RED), s.box((cx - 2, cx + 2), (top + 5, top + 6), (a + 10, b - 1), WHITE)
    s.box(cx, (top + 5, top + 14), a + 6, "fence_steel"), s.put(cx, top + 15, a + 6, LAMP)


def dry_dock(s):
    """露天干船坞：台阶坞壁、龙骨墩、一艘造到一半的大船，坞门外就是港池。"""
    cx, h = DOCK_X, DOCK_HALF
    s.box((cx - h - 4, cx + h + 4), (BED - 1, 0), (DOCK_NORTH - 3, GATE), PAVE)
    for n in range(3):
        s.box((cx - h - 2 + n, cx + h + 2 - n), (BED + 5 - 2 * n, 0), (DOCK_NORTH + n, GATE - 1), "air")
    s.box((cx - h, cx + h), (BED, 0), (DOCK_NORTH + 2, GATE - 1), "air")
    s.box((cx - h - 2, cx + h + 2), (BED, 1), (GATE - 2, GATE), DARK), s.box((cx - h - 2, cx + h + 2), 2, GATE - 1, RAIL)
    for y in (-5, -2):
        s.box((cx - h - 1, cx + h + 1), y, GATE - 2, YELLOW)
    for z in range(DOCK_NORTH + 6, GATE - 8, 5):
        s.box((cx - 1, cx + 1), BED, z, DARK)
        for x in (cx - 6, cx + 6):
            s.put(x, BED, z, YELLOW)
    for z in range(DOCK_NORTH, GATE - 2, 2):
        for x in (cx - h - 3, cx + h + 3):
            s.put(x, 1, z, RAIL)
    # 船头和船底已经上好外板，船身后半截只到水线，尾部还是肋骨。
    grown = lambda t, y: y <= BED + 3 or t < .42 or (t < .7 and y <= BED + 8)
    hull(s, cx, DOCK_NORTH + 8, 84, 10, BED + 1, BED + 14, .92, grown)
    for i in range(12, 74, 12):
        s.box((cx - 9, cx + 9), (BED + 2, BED + 7), DOCK_NORTH + 8 + i, IRON)
    for i in range(6, 34):
        w = round(width((i + .5) / 84, 10)) - 1
        s.box((cx - w, cx + w), BED + 13, DOCK_NORTH + 8 + i, DECK)


def goliath(s, z, load):
    """跨坞龙门吊：两条 A 形腿、箱梁、小车、司机室，吊着一个分段。"""
    a, b, top = DOCK_X - 24, DOCK_X + 24, 44
    for x in (a, b):
        for d in (-7, 7):
            s.beam((x, 2, z + d), (x, top - 1, z + d // 3), YELLOW, 1)
            s.box((x, x + 1), 1, (z + d - 1, z + d + 2), DARK)
        s.box((x, x + 1), 16, (z - 5, z + 6), YELLOW)
    s.box((a - 6, b + 7), (top, top + 4), (z - 2, z + 3), YELLOW), s.box((a - 6, b + 7), top + 2, (z - 2, z + 3), DARK)
    s.box((a - 6, b + 7), top + 5, z - 2, RAIL), s.box((a - 6, b + 7), top + 5, z + 3, RAIL)
    x = DOCK_X
    s.box((x - 4, x + 4), (top + 5, top + 7), (z - 2, z + 3), WHITE), s.box((x + 6, x + 9), (top - 4, top - 1), (z - 1, z + 2), "glass")
    for d in (-5, 5):
        s.box(x + d, (load + 7, top - 1), z, "fence_steel")
    s.box((x - 7, x + 7), load + 6, (z, z + 1), YELLOW), s.box((x - 8, x + 8), (load, load + 5), (z - 3, z + 4), WHITE), s.box((x - 8, x + 8), load + 1, (z - 3, z + 4), RED)
    s.box((x - 7, x + 7), (load, load + 5), (z - 2, z + 3), "air"), s.box(x, (load, load + 5), (z - 3, z + 4), IRON)


def rails(s):
    for x in (DOCK_X - 24, DOCK_X + 24):
        s.box((x, x + 1), 0, (DOCK_NORTH - 6, GATE - 4), DARK)


def block_yard(s):
    """分段堆场：涂好漆的船体分段架在墩上，等龙门吊来吊。"""
    for k, (x, z) in enumerate(((150, -70), (150, -50), (150, -30), (150, -10), (172, -70), (172, -50), (172, -30), (172, -10))):
        s.box((x - 7, x + 7), 1, (z - 4, z - 3), DARK), s.box((x - 7, x + 7), 1, (z + 3, z + 4), DARK)
        tone = (WHITE, RED, WHITE, IRON)[k % 4]
        for y in range(2, 9):
            w = 7 if y > 3 else 5
            s.box((x - w, x + w), y, (z - 6, z + 6), RED if y < 4 else tone), s.box((x - w + 1, x + w - 1), y, (z - 6, z + 6), "air" if y > 2 else RED)
        for q in range(z - 5, z + 6, 5):
            for y in range(3, 9):
                s.put(x - 6, y, q, IRON), s.put(x + 6, y, q, IRON)


def plate_yard(s):
    """钢板堆场：一摞摞钢板，上面一台小龙门吊往切割线送料。"""
    for x in (-104, -92, -80):
        for z in range(-78, -20, 14):
            s.box((x, x + 8), 1, (z, z + 1), DARK), s.box((x, x + 8), 1, (z + 8, z + 9), DARK)
            s.box((x, x + 8), (2, 3 + (x + z) % 3), (z, z + 9), IRON)
    for z in (-50, -45):
        s.box((-108, -69), (13, 14), z, YELLOW)
        for x in (-108, -69):
            s.box(x, (1, 13), z, YELLOW)
    s.box((-91, -87), (15, 16), (-51, -44), DARK), s.box(-89, (6, 13), -48, "fence_steel"), s.box((-92, -86), 5, (-49, -46), YELLOW)


def quay_crane(s, x, z):
    """码头门座吊：四条腿、转台和斜臂。"""
    for i in (0, 8):
        for k in (0, 8):
            s.box(x + i, (1, 12), z + k, YELLOW)
    s.box((x - 1, x + 9), (12, 13), (z - 1, z + 9), DARK), s.box((x + 1, x + 7), (14, 20), (z + 1, z + 7), WHITE), s.box((x + 2, x + 6), (16, 18), z + 7, "glass"), s.box((x + 2, x + 6), (21, 30), (z + 2, z + 4), YELLOW)
    s.beam((x + 3, 20, z + 7), (x + 3, 38, z + 36), YELLOW, 1)
    s.box(x + 4, (14, 37), z + 36, "fence_steel"), s.box((x + 2, x + 6), (12, 13), (z + 34, z + 38), DARK)


def moored(s):
    """靠泊的大船，和一排刚下水的小船。小船是真的整船。"""
    frigate(s, -40, 36)
    for x in (-68, -20):
        quay_crane(s, x, 14)
    s.box((14, 70), 0, (44, 46), "planks"), s.box((40, 42), 0, (30, 44), "planks")
    for x in range(20, 70, 12):
        s.stand("boat", x, 0, 60)
        s.put(x, 1, 45, DARK)


def office(s):
    """放样楼和办公楼：玻璃幕墙，屋顶停机坪。"""
    xs, zs = (-146, -118), (-74, -46)
    s.hall(xs, zs, 24, wall=WHITE, accent=BLUE, bay=7, bands=((2, 4), (7, 9), (12, 14), (17, 19), (22, 23)), glass="glass")
    for y in (5, 10, 15, 20):
        s.box((xs[0] + 1, xs[1] - 1), y, (zs[0] + 1, zs[1] - 1), PAVE)
        s.lights(xs, zs, y - 1, LAMP, (9, 9))
    s.disc(-132, -60, 9, 26, DARK), s.ring(-132, -60, 9, 26, YELLOW)
    s.door(-134, zs[1], 4, 4)
    for x in range(-150, -112, 9):
        s.tree(x, -36, 5, "leaves")
    for x in range(-150, -112, 9):
        s.tree(x, -84, 6, "leaves")
