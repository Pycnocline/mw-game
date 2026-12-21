"""浮礁露头、遗迹锚点与档案柜房间的参考实现。"""

from worldgen_oracle_core import below, hash3, roll

ISLAND = 0x52460000
RUIN = 0x52550000
ROOMS = RUIN + 0x100
# 遗迹档案柜的层与种类：第 2 层没有。
ARCHIVE_KIND = {1: "ruin_archive", 3: "ruin_archive_far", 4: "ruin_archive_deep"}


def scatter(cell, margin, reach, c, value):
    return c * cell + margin + value % (cell - 2 * margin)


def island_in_cell(seed, cx, cz):
    """岛参数：单元 96、边距 24、出现率 6000、半径 8..=20、厚 4..=10、高 80..=160。"""
    r = lambda s: roll(seed, ISLAND + s, cx, 0, cz)
    if r(0) >= 6000:
        return None
    x, z = scatter(96, 24, 20, cx, r(1)), scatter(96, 24, 20, cz, r(2))
    y = 80 + r(3) % 81
    radius = 8 + r(4) % 13
    thickness = 4 + (radius - 8) * 6 // 12
    theme = ("crystal", "slag", "tundra")[r(5) % 3]
    rot = r(6) % 4
    dirs = [(1, 0), (0, 1), (-1, 0), (0, -1)]

    def site(i):
        dx, dz = dirs[(rot + i) % 4]
        d = 2 + r(7 + i) % (radius - 1)
        return [x + dx * d, y + 1, z + dz * d]
    return {"center": [x, y, z], "radius": radius, "thickness": thickness,
            "theme": theme, "cluster": site(0), "specialty": [site(1), site(2), site(3)]}


def sign(v):
    return (v > 0) - (v < 0)


def island_outcrops(p):
    """簇正下方一格与朝岛心的相邻一格；冻土主题没有。"""
    if p["theme"] == "tundra":
        return []
    (cx, cy, cz), (kx, ky, kz) = p["center"], p["cluster"]
    return [[kx, ky - 1, kz], [kx - sign(kx - cx), ky - 1, kz - sign(kz - cz)]]


def anchor_in_cell(seed, height, cx, cz):
    """遗迹锚点：单元 128、边距 24、出现率 3000、地表 >= 64、周围八点高差 <= 6。"""
    r = lambda s: roll(seed, RUIN + s, cx, 0, cz)
    if r(0) >= 3000:
        return None
    x, z = scatter(128, 24, 9, cx, r(1)), scatter(128, 24, 9, cz, r(2))
    surface = height(x, z)
    if surface < 64:
        return None
    hs = [height(x + dx, z + dz) for dx in (-9, 0, 9) for dz in (-9, 0, 9)]
    if max(hs) - min(hs) > 6:
        return None
    return {"x": x, "z": z, "surface": surface}


def ruin_anchors_in(seed, height, lo, hi):
    """足迹（锚点 ±9）与闭矩形 [lo, hi] 相交的锚点，按单元 z 再 x 排列。"""
    out = []
    for cz in range((lo[1] - 9) // 128, (hi[1] + 9) // 128 + 1):
        for cx in range((lo[0] - 9) // 128, (hi[0] + 9) // 128 + 1):
            a = anchor_in_cell(seed, height, cx, cz)
            if a and lo[0] - 9 <= a["x"] <= hi[0] + 9 and lo[1] - 9 <= a["z"] <= hi[1] + 9:
                out.append(a)
    return out


def plan_ruin(seed, a, cx, cz):
    """四层的到达房、楼梯房、箱子房与档案房。档案房在箱子之后再取一间，第 2 层不放。"""
    ident = 0
    for i in range(5):
        ident = (ident * 10000 + roll(seed, RUIN + 10 + i, cx, a["surface"], cz)) & ((1 << 64) - 1)
    arrival, layers = 4, []
    for k in range(1, 5):
        r = lambda s: roll(seed, ROOMS + s, cx, k, cz)
        stair = (arrival + 1 + r(0) % 8) % 9 if k < 4 else None
        cand = [m for m in range(9) if m != arrival and m != stair]
        chests = []
        for n in range(2):
            chests.append(cand.pop(r(1 + n) % len(cand)))
        archive = cand.pop(r(9) % len(cand))
        layers.append({"k": k, "arrival": arrival, "stair": stair, "chests": chests,
                       "archive_room": archive if k in ARCHIVE_KIND else None,
                       "archive": ARCHIVE_KIND.get(k)})
        if stair is not None:
            arrival = stair
    return {"id": ident, "layers": layers}


def compass(seed, height, at):
    """256 格内最近遗迹的八向方位：0 正东，逆时针；分界用 5/12。没有则为 None。"""
    ax, az = at
    found = ruin_anchors_in(seed, height, [ax - 256, az - 256], [ax + 256, az + 256])
    near = sorted(((a["x"] - ax) ** 2 + (a["z"] - az) ** 2, a["x"], a["z"]) for a in found)
    if not near or near[0][0] > 256 * 256:
        return None
    dx, dz = near[0][1] - ax, near[0][2] - az
    if 12 * abs(dz) <= 5 * abs(dx):
        return 0 if dx >= 0 else 4
    if 12 * abs(dx) <= 5 * abs(dz):
        return 2 if dz >= 0 else 6
    return {(True, True): 1, (False, True): 3, (False, False): 5, (True, False): 7}[dx >= 0, dz >= 0]
