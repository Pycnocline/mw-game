"""轨道位的参考实现：单元 512、边距 96、高度 128，只有深外域与浮礁带能建站体。"""

from worldgen_oracle_core import below, hash3

INDEX = {"deep": 3, "reef": 4}
CELL, MARGIN, HEIGHT = 512, 96, 128
SALT = 0x4F420000


def orbit_slots_in(region, seed, rect):
    """水平位置落在闭矩形内的轨道位 [x, y, z, 种类]，先 z 单元后 x 单元。"""
    if region not in INDEX:
        return []
    x0, z0, x1, z1 = rect
    out = []
    for cz in range(z0 // CELL, z1 // CELL + 1):
        for cx in range(x0 // CELL, x1 // CELL + 1):
            def draw(slot, n):
                return below(hash3(seed, SALT + INDEX[region] * 256 + slot, cx, 0, cz), n)
            roll = draw(0, 10000)
            if roll >= 6000:
                continue
            x = cx * CELL + MARGIN + draw(1, CELL - 2 * MARGIN)
            z = cz * CELL + MARGIN + draw(2, CELL - 2 * MARGIN)
            if x0 <= x <= x1 and z0 <= z <= z1:
                out.append([x, HEIGHT, z, "gas" if roll < 2500 else "rock"])
    return out
