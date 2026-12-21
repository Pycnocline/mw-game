"""试验地块格布局的参考实现。螺旋用逐步行走得到，不用被测实现的闭式。"""

CELL, OFFSET, BASE_Y, SIZE, HALF = 128, 32, 64, 64, 128


def spiral(count):
    """从原点起按边长 1,1,2,2,3,3… 行走，方向依次为 -x、-z、+x、+z。"""
    out, x, z, length, turn = [(0, 0)], 0, 0, 1, 0
    dirs = [(-1, 0), (0, -1), (1, 0), (0, 1)]
    while len(out) < count:
        for _ in range(2):
            dx, dz = dirs[turn % 4]
            for _ in range(length):
                x, z = x + dx, z + dz
                out.append((x, z))
            turn += 1
        length += 1
    return out[:count]


def block_at(pos):
    """方块类别：boundary、void_fill、open；不属于任何地块为 None。"""
    i, j = pos[0] // CELL, pos[2] // CELL
    if not (-HALF <= i < HALF and -HALF <= j < HALF):
        return None
    rel = [pos[0] - (i * CELL + OFFSET), pos[1] - BASE_Y, pos[2] - (j * CELL + OFFSET)]
    if any(r < -1 or r > SIZE for r in rel):
        return None
    if any(r in (-1, SIZE) for r in rel):
        return "boundary"
    return "void_fill" if rel[1] == 0 else "open"
