"""熔星炉上环的路：楼梯塔和登环桥，由 gen_star_forge_parts.py 调用。

塔在炉心与控制台之间，平台上起步，绕三圈半到 42 格高，桥从塔顶伸到外环内侧甲板的边上。
台阶每级半格，走上去不用跳：整格与下半砖交替。这里的 y 是格子中心，平台顶面在 0.5。
"""

from gen_star_forge import box, cells, put

LEFT, RIGHT = -5, 4
NEAR, FAR = 31, 22  # 靠控制台的一侧、靠环的一侧
TOP = 42
# 每段六级，四段一圈，共十四段。最后停在靠环一侧。
FLIGHTS, STEPS = 14, 6
# 外环内侧甲板的边在 z 约 10.6，再往外是圆角；桥到 z 13 为止，与圆角留约 0.2 格。
LIP, HALF = 13, 4


def step(x, z, k):
    """第 k 级，顶面在 0.5 + k/2。"""
    y = (k + 1) // 2
    put((x, y, z), "Pb" if k % 2 == 0 else "Sl")
    if k % 2:
        put((x, y - 1, z), "D")


def rail(at, k):
    y = (k + 1) // 2
    put((at[0], y, at[1]), "G")
    put((at[0], y + 1, at[1]), "R")


def stairs():
    k = 0
    for flight in range(FLIGHTS):
        side = flight % 4
        for i in range(STEPS + 2):
            # 前六格是台阶，后两格是转角平台。
            k += i < STEPS
            along = 2 + i
            for w in (0, 1):
                x, z = [(LEFT + along, NEAR - w), (RIGHT - w, NEAR - along), (RIGHT - along, FAR + w),
                        (LEFT + w, FAR + along)][side]
                step(x, z, k)
                edge = [(x, NEAR + 1), (RIGHT + 1, z), (x, FAR - 1), (LEFT - 1, z)][side]
                if w == 0:
                    rail(edge, k)
            if i >= STEPS and k < FLIGHTS * STEPS:
                # 转角平台还有一条外边。
                rail([(RIGHT + 1, NEAR - i % 2), (RIGHT - i % 2, FAR - 1),
                      (LEFT - 1, FAR + i % 2), (LEFT + i % 2, NEAR + 1)][side], k)


def frame():
    for x in (LEFT - 1, RIGHT + 1):
        for z in (FAR - 1, NEAR + 1):
            box((x, 1, z), (x, TOP + 4, z), "Pr")
            put((x, TOP + 5, z), "a")
            for y in range(6, TOP, 6):
                put((x, y, z), "a")
    # 中柱：四角立柱夹一条灯。
    for y in range(1, TOP):
        for x in (-2, 1):
            for z in (25, 28):
                put((x, y, z), "G" if y % 6 == 0 else "D")
        if y % 6 not in (0, 1):
            for x, z in ((-2, 26), (-2, 27), (1, 26), (1, 27), (-1, 25), (0, 25), (-1, 28), (0, 28)):
                put((x, y, z), "a" if y % 6 == 3 else "L")


def floor(x, z, key):
    if (x, TOP, z) not in cells:
        put((x, TOP, z), key)


def bridge():
    for x in range(LEFT, RIGHT - 1):
        for z in range(FAR, NEAR - 1):
            floor(x, z, "a" if (x, z) in ((-1, 25), (0, 25), (-1, 28), (0, 28)) else "Pb")
    for z in range(FAR + 2, NEAR - 1):
        put((RIGHT - 2, TOP + 1, z), "R")
    for x in range(LEFT, RIGHT - 1):
        put((x, TOP + 1, NEAR - 2), "R")
    for z in range(FAR, NEAR - 1):
        put((LEFT, TOP + 1, z), "R")
    for z in range(LIP, FAR):
        for x in range(-HALF, HALF + 1):
            edge = abs(x) == HALF
            if z < LIP + 2:
                put((x, TOP, z), "Sl")
                continue
            put((x, TOP, z), "a" if edge and z % 2 else ("G" if edge else "Pb"))
            if edge:
                put((x, TOP + 1, z), "R")
            elif z > LIP + 4 and abs(x) in (1, 2):
                put((x, TOP - 1, z), "D")
        if z > LIP + 6:
            put((-HALF, TOP - 1, z), "D")
            put((HALF, TOP - 1, z), "D")
    for x in (-HALF, HALF):
        box((x, TOP + 1, LIP + 3), (x, TOP + 3, LIP + 3), "Pr")
        put((x, TOP + 4, LIP + 3), "a")


def build():
    stairs()
    frame()
    bridge()
    # 塔顶出口不留护栏，桥面与塔顶连通。
    for x in range(-HALF + 1, HALF):
        cells.pop((x, TOP + 1, FAR - 1), None)
