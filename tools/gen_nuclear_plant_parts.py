"""核电站厂区造型的通用厂房件与单体：墙板、屋顶、门、桁架、圆筒、冷却塔、排气塔。"""

import math

# 墙板、壁柱、屋顶、玻璃、立柱和桁架用各工厂通用的厂房件，塔和地面用混凝土与玄武岩。
WALL, TRIM, ROOF, GLASS = "plant_wall", "plant_housing", "plant_roof", "plant_glass"
COLUMN, TRUSS = "plant_column", "plant_truss"
CONCRETE, ASPHALT, BASE = "concrete", "cooled_basalt", "vault_slate_brick"
STEEL, HOT, COLD = "metal_block", "copper_block", "line_casing_t1"
GRATE, RAIL, PANEL, LAMP = "floor_grate", "fence_steel", "vault_panel_lit_bright", "exp_lamp_on"
BLUE, AIR = "deco_resolver_ring_lamp", "air"
VENT, SHUTTER, PLUME = "plant_exhaust", "door_shutter", "cooling_tower"
cells = {}


def put(x, y, z, block):
    cells[(int(x), int(y), int(z))] = block


def box(x0, y0, z0, x1, y1, z1, block):
    for x in range(min(x0, x1), max(x0, x1) + 1):
        for y in range(min(y0, y1), max(y0, y1) + 1):
            for z in range(min(z0, z1), max(z0, z1) + 1):
                cells[(x, y, z)] = block


def walls(x0, y0, z0, x1, y1, z1, block):
    for z in (z0, z1):
        box(x0, y0, z, x1, y1, z, block)
    for x in (x0, x1):
        box(x, y0, z0, x, y1, z1, block)


def line(a, b, block):
    n = max(abs(b[i] - a[i]) for i in range(3)) or 1
    for k in range(n + 1):
        put(*[round(a[i] + (b[i] - a[i]) * k / n) for i in range(3)], block)


def disc(cx, y, cz, r, block, inner=-1.0):
    """水平圆片；给出 `inner` 时只留圆环。"""
    n = int(r) + 1
    for dx in range(-n, n + 1):
        for dz in range(-n, n + 1):
            if inner < math.hypot(dx, dz) <= r:
                put(cx + dx, y, cz + dz, block)


def drum(x0, x1, y, z, r, block, ends=None):
    """横放的圆筒，沿 x。"""
    n = int(r) + 1
    for x in range(x0, x1 + 1):
        for dy in range(-n, n + 1):
            for dz in range(-n, n + 1):
                if math.hypot(dy, dz) <= r:
                    put(x, y + dy, z + dz, ends if ends and x in (x0, x1) else block)


def shell(x0, z0, x1, z1, y0, h, bands=(), pitch=8):
    """外墙：墙板、带形窗、白色壁柱、平屋顶与女儿墙。"""
    walls(x0, y0, z0, x1, h, z1, WALL)
    if y0 == 1:
        walls(x0, 1, z0, x1, 2, z1, CONCRETE)
    for low, high in bands:
        walls(x0, low, z0, x1, high, z1, GLASS)
    for x in [*range(x0, x1 + 1, pitch), x1]:
        for z in (z0, z1):
            box(x, y0, z, x, h, z, TRIM)
    for z in [*range(z0, z1 + 1, pitch), z1]:
        for x in (x0, x1):
            box(x, y0, z, x, h, z, TRIM)
    box(x0, h + 1, z0, x1, h + 1, z1, ROOF)
    walls(x0, h + 1, z0, x1, h + 2, z1, TRIM)
    if y0 == 1:
        box(x0 + 1, 0, z0 + 1, x1 - 1, 0, z1 - 1, CONCRETE)


def gate(x, z, half, h, along_x=True):
    """开敞的大门洞，带铜色门框。"""
    for d in range(-half - 1, half + 2):
        for y in range(1, h + 2):
            frame = abs(d) > half or y > h
            at = (x + d, y, z) if along_x else (x, y, z + d)
            put(*at, HOT if frame else AIR)


def sealed_gate(x, z, half, h):
    """封闭的大门：玻璃幕墙中间开一道三格宽的卷帘门，厂房要靠它不漏风。"""
    gate(x, z, half, h)
    for d in range(-half - 1, half + 2):
        for y in range(1, h + 2):
            if abs(d) > half or y > h:
                put(x + d, y, z, TRIM)
            else:
                put(x + d, y, z, SHUTTER if abs(d) <= 1 and y <= 4 else GLASS)


def stairs(x, z, y0, y1, step):
    """直跑楼梯，两格宽，每级一格；`step` 是沿 x 的走向。"""
    for i in range(y1 - y0 + 1):
        for dz in (0, 1):
            put(x + step * i, y0 + i, z + dz, BASE)
            for up in range(1, 4):
                if cells.get((x + step * i, y0 + i + up, z + dz)) not in (None, BASE):
                    put(x + step * i, y0 + i + up, z + dz, AIR)


def lattice_stack(cx, cz, h):
    """三柱桁架排气塔：三条腿向上收拢，中间一根带铜环的烟管。"""
    top = int(h * 0.8)

    def leg(k, y):
        r = 13 - 9 * min(y / top, 1)
        a = math.radians(90 + 120 * k)
        return round(cx + r * math.cos(a)), y, round(cz + r * math.sin(a))

    for k in range(3):
        for y in range(1, top + 4):
            x, _, z = leg(k, min(y, top))
            box(x, y, z, x + (y < h * 0.4), y, z, COLUMN)
        for y in range(1, top, 10):
            up = min(y + 10, top)
            line(leg(k, y), leg((k + 1) % 3, up), TRUSS)
            line(leg((k + 1) % 3, y), leg(k, up), TRUSS)
            line(leg(k, up), leg((k + 1) % 3, up), STEEL)
    for y in range(1, h + 1):
        disc(cx, y, cz, 3.3, HOT if y > h - 4 or y % 16 < 2 else CONCRETE, 2.0)
    for y in (top, h - 6):
        disc(cx, y, cz, 5.4, GRATE, 3.3)
        for k in range(8):
            a = math.radians(45 * k)
            put(round(cx + 5 * math.cos(a)), y + 1, round(cz + 5 * math.sin(a)), LAMP if k % 2 else RAIL)


def cooling_tower(cx, cz, h=58, base=23, neck=13.5):
    """双曲线冷却塔：底部一圈斜柱进风，里面是水池和一条栈桥，可以走进去抬头看天。"""
    waist = h * 0.74
    slope = waist / math.sqrt((base / neck) ** 2 - 1)
    for y in range(1, h + 1):
        r = neck * math.sqrt(1 + ((y - waist) / slope) ** 2)
        n = int(r) + 2
        for dx in range(-n, n + 1):
            for dz in range(-n, n + 1):
                if not r - 1.35 < math.hypot(dx, dz) <= r + 0.25:
                    continue
                turn = math.degrees(math.atan2(dz, dx)) % 18
                if y > 7:
                    put(cx + dx, y, cz + dz, TRIM if y > h - 3 or y == 8 else CONCRETE)
                elif abs(turn - 9 - (y - 4) * 1.6) < 3.2 or abs(turn - 9 + (y - 4) * 1.6) < 3.2:
                    put(cx + dx, y, cz + dz, TRIM)
    # 收腰处一层镂空格栅，白汽从这里往上冒，站在塔底还能从缝里看见天。
    for dx in range(-n, n + 1):
        for dz in range(-n, n + 1):
            if math.hypot(dx, dz) <= neck - 1.4 and (dx % 3 == 0 or dz % 3 == 0):
                put(cx + dx, round(waist), cz + dz, PLUME)
    disc(cx, 0, cz, base - 1, "water")
    disc(cx, 0, cz, base + 1, BASE, base - 1)
    for z in range(cz - base - 1, cz + base + 2):
        box(cx - 1, 1, z, cx + 1, 1, z, GRATE)
        if abs(z - cz) % 9 == 0:
            for x in (cx - 1, cx + 1):
                put(x, 2, z, LAMP)


def tank(cx, cz, r, h):
    """立式储罐。"""
    for y in range(1, h + 1):
        disc(cx, y, cz, r, HOT if y == h - 2 else TRIM, r - 1.2)
    disc(cx, h + 1, cz, r - 0.6, STEEL)


def lamp_post(x, z, h=5):
    box(x, 1, z, x, h, z, RAIL)
    put(x, h + 1, z, LAMP)
