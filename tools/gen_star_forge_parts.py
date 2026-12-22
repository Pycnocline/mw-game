"""熔星炉各部分造型，由 gen_star_forge.py 调用。"""

import math
import random

import numpy as np

import gen_star_forge_access
from gen_star_forge import CORE_Y, RING_FLAT, RING_RADIUS, ball, beam, box, cells, line, put, rot, rotor, rotors, shell, torus


def platform(radius):
    reach = lambda x, z: max(abs(x), abs(z), (abs(x) + abs(z)) * 0.71)
    for x in range(-radius, radius + 1):
        for z in range(-radius, radius + 1):
            d, r = reach(x, z), math.hypot(x, z)
            if d > radius:
                continue
            angle = math.degrees(math.atan2(z, x)) % 360
            key = "D" if int(d) % 11 == 0 else "F"
            if angle % 22.5 < 48 / max(r, 8):
                key = "L"
            if int(r) in (int(radius * 0.42), int(radius * 0.72)):
                key = "a"
            put((x, 0, z), key)
            if d > radius - 3:
                put((x, 1, z), "Pb" if d <= radius - 1 else "G")
            if d > radius - 1 and (x + z) % 5 == 0:
                put((x, 2, z), "Pr")
                put((x, 3, z), "a" if (x + z) % 10 == 0 else "Gg")
    for i in range(4):
        rim = radius * 0.38 - i * 4
        for x in range(-radius, radius + 1):
            for z in range(-radius, radius + 1):
                d = reach(x, z)
                if rim - 3 < d <= rim:
                    for y in (1 + i * 2, 2 + i * 2):
                        top = d > rim - 1 and y == 2 + i * 2
                        put((x, y, z), "G" if top else ("Pr" if (x + z) % 4 else "a"))


def houses(radius, count):
    for k in range(count):
        a = 2 * math.pi * k / count
        x, z = radius * math.cos(a), radius * math.sin(a)
        box((x - 4, 1, z - 4), (x + 4, 6, z + 4), "Pb", True)
        box((x - 4, 3, z - 4), (x + 4, 3, z + 4), "V", True)
        for dx in (-4, 4):
            for dz in (-4, 4):
                box((x + dx, 1, z + dz), (x + dx, 8, z + dz), "D")
                put((x + dx, 9, z + dz), "a")
        box((x - 3, 7, z - 3), (x + 3, 7, z + 3), "G", True)
        box((x - 1, 7, z - 1), (x + 1, 11, z + 1), "C")
        put((x, 12, z), "a")
        line((x * 0.86, 2, z * 0.86), (x * 0.45, 2, z * 0.45), "Cu")


def core():
    c = (0, CORE_Y, 0)
    ball(c, 9, "h")
    shell(c, 9, lambda la, lo, d: "@shell", 1.6)
    put(c, "@core")
    shell(c, 11.5, lambda la, lo, d: "a" if (lo % 30 < 8 or abs(la) < 5) else None)

    def cage(la, lo, d):
        if abs(la) < 9:
            return None
        if lo % 45 < 8:
            return "G" if abs(la) % 18 < 6 else "D"
        return "C" if abs(la) % 24 < 5 else None

    def petal(la, lo, d):
        q = (lo + 22.5) % 45
        if q < 7 or q > 38 or abs(la) < 13 or abs(la) > 68:
            return None
        if q < 10 or q > 35 or abs(la) < 17:
            return "G"
        if 20 < q < 25:
            return "a" if int(abs(la) / 7) % 2 else "K"
        if 34 < abs(la) < 39:
            return "D"
        return "P" if d > 22.2 else "L"

    shell(c, 17, cage, 1.6)
    shell(c, 23, petal, 2.0)
    torus(c, 32, 3, 2.5, np.eye(3), "a", 24)


def arms():
    """四根对角大柱与 z 轴两根小臂，都避开竖立的外环。"""
    for k in (1, 3, 5, 7, 2, 6):
        ca, sa = math.cos(k * math.pi / 4), math.sin(k * math.pi / 4)
        at = lambda r, y: (r * ca, y, r * sa)
        face = np.array([-ca, 0, -sa])
        big = k % 2 == 1
        pts = [(56, 1), (61, 40), (57, 92), (54, 112), (50, 116)] if big else [(48, 1), (46, 40), (36, 80), (30, 96)]
        for i, ((r0, y0), (r1, y1)) in enumerate(zip(pts, pts[1:])):
            w0, w1 = (3.2 - i * 0.5, 2.7 - i * 0.5) if big else (2.2 - i * 0.3, 1.9 - i * 0.3)
            beam(at(r0, y0), at(r1, y1), w0, w1, face)
        foot = 56 if big else 48
        box(np.array(at(foot, 1)) - (5, 0, 5), np.array(at(foot, 1)) + (5, 4, 5), "Z")
        box(np.array(at(foot, 5)) - (4, 0, 4), np.array(at(foot, 5)) + (4, 6, 4), "O", True)
        if big:
            beam(at(60, 92), at(63, 140), 2, 0.8, face)
            ball(at(63, 143), 2.4, "a")
            line(at(63, 138), at(54, 116), "D")
            beam(at(54, 112), at(18, 112), 2, 1.4, face)
        else:
            ball(at(29, 96), 3, "M")
            line(at(29, 96), (0, CORE_Y - 18, 0), "a")


def crown():
    for y in range(1, 9):
        r = 13 - y * 0.145
        for i in range(int(r * 14)):
            a = 2 * math.pi * i / int(r * 14)
            key = "C" if y % 4 < 2 else ("G" if y % 8 == 3 else "D")
            if int(a / (2 * math.pi) * 16) % 4 == 0:
                key = "P"
                put(((r + 1) * math.cos(a), y, (r + 1) * math.sin(a)), "Pr")
            put((r * math.cos(a), y, r * math.sin(a)), key)
    torus((0, 10, 0), 15, 1, 0.8, np.eye(3), "a", 16)
    box((-1, 9, -1), (1, 11, 1), "h")
    for y, r in [(134, 14), (137, 12), (140, 10), (143, 8)]:
        torus((0, y, 0), r, 1.2, 0.7, np.eye(3), "a", 12, "P" if y % 2 else "G")
        for k in range(6):
            a = k * math.pi / 3
            line((r * math.cos(a), y, r * math.sin(a)), (0, y + 4, 0), "D")
    for y in range(CORE_Y + 9, 200):
        put((0, y, 0), "a")
        if y < 160 and y % 2 == 0:
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                put((dx, y, dz), "h")
    rn = random.Random(3)
    for _ in range(26):
        a, r = rn.random() * 6.283, rn.uniform(46, 60)
        y, h = CORE_Y + rn.uniform(-14, 18), rn.randint(2, 6)
        x, z = r * math.cos(a), r * math.sin(a)
        box((x, y, z), (x + 1, y + h, z + 1), "D")
        put((x, y + h + 1, z), "a")
        put((x, y - 1, z), "a")


def ring():
    """清出外环周围 16 格，再放支承骨架与八根辐条。

    人走在环内侧时头朝环心，辐条留到半径 60 以内，不挡路。
    """
    for x, y, z in list(cells):
        across = math.hypot(max(abs(z) - RING_FLAT, 0), math.hypot(x, y - CORE_Y) - RING_RADIUS)
        if across - 6 < 16:
            del cells[(x, y, z)]

    def inside(x, y, z):
        u = math.hypot(x, y - CORE_Y) - RING_RADIUS
        return math.hypot(max(abs(z) - RING_FLAT, 0), u) <= 2.5

    for x in range(-81, 82):
        for dy in range(-81, 82):
            y = CORE_Y + dy
            if not 72 <= math.hypot(x, dy) <= 81:
                continue
            for z in range(-14, 15):
                corners = ((x + i, y + j, z + k) for i in (-0.5, 0.5) for j in (-0.5, 0.5) for k in (-0.5, 0.5))
                u = math.hypot(x, dy) - RING_RADIUS
                if not all(inside(*p) for p in corners) or math.hypot(max(abs(z) - 9, 0), u) <= 0.6:
                    continue
                rib = math.atan2(dy, x) % (2 * math.pi) * RING_RADIUS % 16 < 2
                key = "G" if rib else ("L" if z % 7 == 0 else "D")
                put((x, y, z), "a" if rib and abs(z) < 2 else key)
    for k in range(8):
        a = k * math.pi / 4 + math.pi / 8
        at = lambda r: (r * math.cos(a), CORE_Y + r * math.sin(a), 0)
        beam(at(24), at(58), 1.6, 1.6, np.array([0, 0, 1]))
        ball(at(59), 2.2, "a")
    for x, y, z in list(cells):
        if abs(z) <= 3 and 70.0 < math.hypot(x, y - CORE_Y) < 73:
            del cells[(x, y, z)]


def turning():
    """会转的部分。倾角和 star_forge_rotors.rs 里的一致；挡在转动路上的静止方块在这里挖掉。"""
    rotor("outer", lambda c: torus(c, 42, 2, 2, np.eye(3), "c", 36, "Pm"))
    rotor("inner", lambda c: torus(c, 26, 1, 1, np.eye(3), "a", 18, studs=False))
    for name, turn in [("outer", rot("z", math.radians(26))), ("inner", rot("x", math.radians(72)))]:
        swept = {b for p in rotors[name] for b in profile(np.array(p) + 0.5, np.eye(3))}
        near = {(r + i, y + j) for r, y in swept for i in (-1, 0, 1) for j in (-1, 0, 1)}
        for p in list(cells):
            if near.intersection(profile(np.array(p) - (0, CORE_Y, 0), turn)):
                del cells[p]


def profile(center, turn):
    """一格转到环的格子里以后，八个角和中心各离轴多远、多高，按半格取整。"""
    corners = np.array([(0, 0, 0)] + [(i, j, k) for i in (-0.5, 0.5) for j in (-0.5, 0.5) for k in (-0.5, 0.5)])
    q = (center + corners) @ turn
    return zip((np.hypot(q[:, 0], q[:, 2]) * 2).astype(int), np.floor(q[:, 1] * 2).astype(int))


def build():
    platform(54)
    houses(42, 6)
    core()
    arms()
    crown()
    ring()
    turning()
    gen_star_forge_access.build()
