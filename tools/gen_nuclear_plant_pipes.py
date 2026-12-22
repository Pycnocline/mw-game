"""核电站厂区的真管道：每座堆芯的蒸汽送去一台汽轮机，冷凝水回到堆芯旁的水罐，再进堆芯。

游戏里的流体管只认两头各接一个端口、中间不分叉的一条线，所以每条管单独走，管与管之间至少隔一格。
路线用最短路求：尽量走空中，要穿墙穿梁就把那一格换成管子。
"""

import heapq

from gen_nuclear_plant_parts import AIR, BASE, HOT, ROOF, STEEL, TRIM, WALL, cells, put

PIPE, TANK, STEAM_PORT, WATER_PORT = (
    "fluid_pipe_t3", "mass_tank_t0", "fission_steam_port_t3", "port_fluid_in_t1")
CARVE = {WALL, TRIM, ROOF, BASE, STEEL, HOT}
STEPS = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))


def around(p):
    return [(p[0] + d[0], p[1] + d[1], p[2] + d[2]) for d in STEPS]


def price(p):
    """走这一格的代价：贴地会挡人，穿墙要开洞，都不如走空中；不能走的给 None。"""
    block = cells.get(p, AIR)
    if p[1] < 1 or p[1] > 20 or (block != AIR and block not in CARVE):
        return None
    return (4 if p[1] < 5 else 1) + (0 if block == AIR else 5)


def route(start, goal, shut):
    low = [min(start[i], goal[i]) - 14 for i in range(3)]
    high = [max(start[i], goal[i]) + 14 for i in range(3)]
    best, came, heap = {start: 0}, {}, [(0, start)]
    while heap:
        cost, p = heapq.heappop(heap)
        if p == goal:
            path = [p]
            while path[-1] != start:
                path.append(came[path[-1]])
            return path[::-1]
        if cost > best[p]:
            continue
        for q in around(p):
            step = price(q)
            if step is None or q in shut or not all(low[i] <= q[i] <= high[i] for i in range(3)):
                continue
            if cost + step < best.get(q, 1 << 30):
                best[q], came[q] = cost + step, p
                heapq.heappush(heap, (cost + step, q))
    raise SystemExit(f"管道走不通：{start} 到 {goal}")


def straight(path):
    """每一格只能挨着前后两格，否则游戏会当成分叉而不流。"""
    own = set(path)
    return all(sum(q in own for q in around(p)) == (1 if p in (path[0], path[-1]) else 2) for p in path)


def connect(cores, turbines):
    """`cores` 是堆芯西北角，`turbines` 是汽轮机中线的 x，一一对应。返回每条管的种类、起点格和下一格。"""
    wanted = []
    for (x, z), t in zip(cores, turbines, strict=True):
        put(x + 3, 2, z + 6, WATER_PORT)
        put(x + 1, 2, z + 6, STEAM_PORT)
        put(x + 3, 2, z + 8, TANK)
        put(x + 3, 1, z + 8, STEEL)
        put(x + 3, 2, z + 7, PIPE)
        wanted.append(("steam", (x + 1, 2, z + 7), (t, 3, 7)))
        wanted.append(("water", (t, 1, 10), (x + 3, 3, z + 8)))
    ends = {p: i for i, (_, a, b) in enumerate(wanted) for p in (a, b)}
    taken = {}
    for i, end in ((i, p) for p, i in ends.items()):
        for p in (end, *around(end)):
            taken.setdefault(p, set()).add(i)
    for x, z in cores:  # 水罐到堆芯的那一格，和罐子周围，别的管都不能碰
        for p in ((x + 3, 2, z + 7), *around((x + 3, 2, z + 7)), *around((x + 3, 2, z + 8))):
            taken.setdefault(p, set()).add(-1)
    out = []
    for i, (kind, start, goal) in enumerate(wanted):
        shut = {p for p, who in taken.items() if who - {i}} - {start, goal}
        path = route(start, goal, shut)
        assert straight(path), f"{kind} 管自己碰到自己：{start}"
        for p in path:
            put(*p, PIPE)
            for q in (p, *around(p)):
                taken.setdefault(q, set()).add(i)
        out.append((kind, path[0], path[1], len(path)))
    return out
