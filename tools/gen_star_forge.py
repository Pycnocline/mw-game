#!/usr/bin/env python3
"""生成熔星炉蓝图数据 star_forge.txt 和会转部分的数据 star_forge_rotors.txt。

依赖 numpy，只在改造型时手动运行：`python3 -B tools/gen_star_forge.py`。
坐标以核心正下方地面为原点生成，写出时平移到控制器。外环表皮以后由弯方块生成，
这里只出环面内的支承骨架，且其余方块与环面相距不少于 16 格。
会转的部分不进蓝图，各自放在以炉心为原点、不倾斜的格子里，原点在格角上，转起来才不偏。
"""

import math
from pathlib import Path

import numpy as np

DATA = Path(__file__).resolve().parent.parent / "crates/mw-structure/data"
CORE_Y = 112
RING_RADIUS = 480 / (2 * math.pi)
RING_FLAT = 10.575
CONTROLLER = (0, 1, 50)
PARTS = ["fuel_port", "ignitor", "burn_console", "upgrade_console", "item_in", "item_out", "fluid_in",
         "hot_out", "molten_out", "plasma_out", "energy_port", "energy_port"]
cells = {}
rotors = {}


def put(p, key):
    cells[tuple(int(round(v)) for v in p)] = key


def rot(axis, t):
    c, s = math.cos(t), math.sin(t)
    m = {"x": [[1, 0, 0], [0, c, -s], [0, s, c]], "y": [[c, 0, s], [0, 1, 0], [-s, 0, c]],
         "z": [[c, -s, 0], [s, c, 0], [0, 0, 1]]}
    return np.array(m[axis])


def box(a, b, key, hollow=False):
    a, b = [int(round(v)) for v in a], [int(round(v)) for v in b]
    for x in range(a[0], b[0] + 1):
        for y in range(a[1], b[1] + 1):
            for z in range(a[2], b[2] + 1):
                if not (hollow and a[0] < x < b[0] and a[1] < y < b[1] and a[2] < z < b[2]):
                    cells[(x, y, z)] = key


def sphere_cells(c, r):
    n = int(r) + 1
    for x in range(-n, n + 1):
        for y in range(-n, n + 1):
            for z in range(-n, n + 1):
                d = math.sqrt(x * x + y * y + z * z)
                if d <= r:
                    yield (c[0] + x, c[1] + y, c[2] + z), d, y, x, z


def ball(c, r, key):
    for p, *_ in sphere_cells(c, r):
        put(p, key)


def shell(c, r, pick, th=1.3):
    for p, d, y, x, z in sphere_cells(c, r):
        if d > r - th:
            key = pick(math.degrees(math.asin(y / d)), math.degrees(math.atan2(z, x)) % 360, d)
            if key:
                put(p, key)


def line(a, b, key):
    a, b = np.array(a, float), np.array(b, float)
    n = int(np.linalg.norm(b - a) * 2) + 1
    for i in range(n + 1):
        put(a + (b - a) * i / n, key)


def torus(c, radius, w, h, turn, glow, seg, arm="P", studs=True):
    """分段铠甲环：内外发光槽、肋条与凸起段。"""
    n = int(2 * math.pi * (radius + w) * 2.4)
    for i in range(n):
        a = 2 * math.pi * i / n
        s = a / (2 * math.pi) * seg
        k, f = int(s), s - int(s)
        bulge = 1 if (k % 3 == 0 and 0.15 < f < 0.85) else 0
        rib = f < 0.09
        at = lambda r, y: np.array(c) + turn @ np.array([r * math.cos(a), y, r * math.sin(a)])
        for dr in np.arange(-w - bulge, w + bulge + 0.01, 0.55):
            for dy in np.arange(-h - bulge, h + bulge + 0.01, 0.55):
                u, v = abs(dr) / (w + bulge), abs(dy) / (h + bulge)
                if u + v > 1.55 or max(u, v) < 0.55:
                    continue
                key = "D"
                if rib:
                    key = "G"
                elif bulge:
                    key = arm
                elif max(u, v) > 0.8:
                    key = arm if k % 3 == 1 else "L"
                if abs(dy) < 0.55 and not rib:
                    key = "K" if bulge else glow
                put(at(radius + dr, dy), key)
        if rib and studs:
            for t in (1, 2):
                put(at(radius, h + t), "G" if t < 2 else glow)
                put(at(radius + w + t, 0), "Gg")


def beam(a, b, wa, wb, face):
    """方截面主梁：角筋、隔段加强箍、朝内发光条。"""
    a, b = np.array(a, float), np.array(b, float)
    length = np.linalg.norm(b - a)
    d = (b - a) / length
    u = np.cross(d, [0, 1, 0] if abs(d[1]) < 0.9 else [1, 0, 0])
    u /= np.linalg.norm(u)
    v = np.cross(d, u)
    if np.dot(u, face) < 0:
        u = -u
    for i in range(int(length * 2) + 1):
        t = i / 2
        collar = t % 8 < 1.6
        w = wa + (wb - wa) * t / length + (1 if collar else 0)
        for x in np.arange(-w, w + 0.01, 0.7):
            for y in np.arange(-w, w + 0.01, 0.7):
                e = max(abs(x), abs(y))
                if e < w - 1.1:
                    continue
                key = "D"
                if abs(x) > w - 1 and abs(y) > w - 1:
                    key = "P"
                if collar:
                    key = "G" if e > w - 1 else "O"
                elif x > w - 0.8 and abs(y) < 0.7:
                    key = "a"
                put(a + d * t + u * x + v * y, key)


def consoles():
    """控制器和各个口、控制台排在正前方平台上。"""
    cx, y, z = CONTROLLER
    for dx, name in enumerate(PARTS, -len(PARTS) // 2):
        put((cx + dx * 2 + 1, y, z - 2), "@" + name)
    for k in range(6):
        put((cx + k * 2 - 5, y, z - 4), "@bay")
        put((cx + k * 2 - 5, y - 1, z - 4), "@socket")
    put(CONTROLLER, "@controller")


def rotor(name, build):
    """`build` 往空格子里放一个会转的部分，中心在原点。"""
    kept = dict(cells)
    cells.clear()
    build((-0.5, -0.5, -0.5))
    rotors[name] = dict(cells)
    cells.clear()
    cells.update(kept)


def write_rotors():
    lines = []
    for name, part in rotors.items():
        for (x, y, z), key in sorted(part.items(), key=lambda c: (c[0][1], c[0][2], c[0][0])):
            last = lines[-1] if lines else None
            if last and last[:3] == [name, y, z] and last[3] + last[4] == x and last[5] == key:
                last[4] += 1
            else:
                lines.append([name, y, z, x, 1, key])
        print(f"{name}：{len(part)} 格")
    text = "".join(" ".join(map(str, line)) + "\n" for line in lines)
    (DATA / "star_forge_rotors.txt").write_text(text)


def write():
    cx, cy, cz = CONTROLLER
    rows = {}
    for (x, y, z), key in cells.items():
        rows.setdefault((y - cy, z - cz, key), []).append(x - cx)
    lines = []
    for (y, z, key), xs in sorted(rows.items()):
        xs.sort()
        start = prev = xs[0]
        for x in xs[1:] + [None]:
            if x != prev + 1:
                lines.append(f"{y} {z} {start} {prev - start + 1} {key}\n")
                start = x
            prev = x
    (DATA / "star_forge.txt").write_text("".join(sorted(lines, key=lambda t: [int(v) for v in t.split()[:3]])))
    print(f"{len(cells)} 格，{len(lines)} 行")


if __name__ == "__main__":
    import sys

    sys.modules["gen_star_forge"] = sys.modules["__main__"]
    import gen_star_forge_parts

    gen_star_forge_parts.build()
    consoles()
    write()
    write_rotors()
