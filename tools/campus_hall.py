"""把厂区造型里的一栋楼变成能开工的厂房：终端、门、排风、过滤、能量口和物品出入口，并导出成一键图纸。

`Hall` 先记下楼的范围，摆好设备后用 `finish` 收尾：从终端灌一遍空气，漏了就报错；按体积排好屋顶的排风扇和过滤单元，
按用电开够能量口。`export` 把墙内这一块写成 `crates/mw-factory-host/data/prints/` 下的图纸。
"""
import re
from pathlib import Path

from campus_kit import Site

ROOT = Path(__file__).resolve().parent.parent
PRINTS = ROOT / "crates/mw-factory-host/data/prints"
SHARED = (ROOT / "crates/mw-factory-host/src/plants/shared.rs").read_text(encoding="utf-8")
# 密封方块以规则代码里的清单为准。
WALLS = set(re.findall(r'"(\w+)"', re.search(r"const WALLS.*?\];", SHARED, re.S).group()))
OTHER = ("door_", "cleanroom_door", "port_", "pipe_t", "cable_t", "plant_filter", "plant_exhaust")
CELLS_PER_FAN, CELLS_PER_FILTER = 4000, 5000
# 一个能量口带多少用电，留了余量。
PER_PORT = 600
PIPE, CABLE, PORT = "pipe_t4", "cable_t5", "port_energy_t5"
# 四面墙：沿哪根轴、往外的方向。
SIDES = {"west": (0, -1), "east": (0, 1), "north": (2, -1), "south": (2, 1)}


def stations(plant):
    """一座厂各种工位的 (宽, 用电)：宽取自造型占格，用电取自玩法数据。"""
    rules = (ROOT / f"crates/mw-factory-host/src/plants/{plant}.rs").read_text(encoding="utf-8")
    power = {b: int(p) for b, p in re.findall(r'block: "(\w+)",.*?power: (\d+),', rules, re.S)}
    bodies = (ROOT / f"crates/mw-machine/data/bodies/{plant}.txt").read_text(encoding="utf-8")
    # 同一个造型的几种设备写在一行里。
    wide = {b: int(w) for names, w in re.findall(r"^((?:[a-z]\w* )+)(\d+) \d+ \d+$", bodies, re.M) for b in names.split()}
    return {b: (wide[b], p) for b, p in power.items()}


def seals(key):
    return key in WALLS or key is not None and key.startswith(OTHER)


def pipe(s, points):
    """两个出入口之间的管：第一点是出口，最后一点是入口，中间按折线走。"""
    path = [points[0]]
    for a, b in zip(points, points[1:]):
        n = max(abs(q - p) for p, q in zip(a, b))
        path += [tuple(p + (q - p) * i // n for p, q in zip(a, b)) for i in range(1, n + 1)]
    for at in path[1:-1]:
        s.put(*at, PIPE)
    s.put(*path[0], "port_item_out"), s.put(*path[-1], "port_item_in")
    s.arrows.append((path[1], path[2]))


class Hall:
    """一栋楼。`top` 是屋顶最高一格。"""

    def __init__(self, s, name, xs, zs, top, terminal="plant_terminal_car"):
        self.s, self.name, self.xs, self.zs, self.top = s, name, xs, zs, top
        self.key, self.power, self.used = terminal, 0, set()

    def _out(self, side, pos, n, y=1):
        """某面墙上 `pos` 处往外第 `n` 格，0 是墙本身。"""
        axis, way = SIDES[side]
        edge = (self.xs if axis == 0 else self.zs)[way > 0] + way * n
        return (edge, y, pos) if axis == 0 else (pos, y, edge)

    def feed(self, side, pos, item, count):
        """墙外一只装满料的抽屉柜，一小段管接进来。"""
        self.s.put(*self._out(side, pos, 0), "port_item_in")
        for n in (1, 2, 3):
            self.s.put(*self._out(side, pos, n), PIPE)
        self.s.put(*self._out(side, pos, 4), "drawer_1")
        self.s.arrows.append((self._out(side, pos, 3), self._out(side, pos, 2)))
        self.s.goods.append((self._out(side, pos, 4), item, count))
        self.used.add((side, pos))

    def ship(self, side, pos):
        """墙外收成品的四格柜。"""
        self.s.put(*self._out(side, pos, 0), "port_item_out")
        for n in (1, 2, 3):
            self.s.put(*self._out(side, pos, n), PIPE)
        self.s.put(*self._out(side, pos, 4), "drawer_4")
        self.s.arrows.append((self._out(side, pos, 1), self._out(side, pos, 2)))
        self.s.product = self._out(side, pos, 4)

    def pour(self, side, pos, fluid, ml):
        """墙外一只灌满的罐，一小段流体管接进来。"""
        self._plumb(side, pos, "port_fluid_in_t4")
        self.s.fluids.append((self._out(side, pos, 4), fluid, ml))

    def drain(self, side, pos):
        """墙外一只空罐，接住流出来的产物。"""
        self._plumb(side, pos, "port_fluid_out_t4")

    def _plumb(self, side, pos, port):
        self.s.put(*self._out(side, pos, 0), port)
        for n in (1, 2, 3):
            self.s.put(*self._out(side, pos, n), "fluid_pipe_t4")
        self.s.put(*self._out(side, pos, 4), "mass_tank_t5")
        self.used.add((side, pos))

    def row(self, kinds, left, z, stations, cabinets=(1, 4)):
        """朝南并排摆一组：`kinds` 从西往东是工位或上下料台；控制柜和配电柜站在正面，`cabinets` 是它们离西头几格。返回东头。"""
        for name, wide, at, front in (("plant_control", 2, left + cabinets[0], z + 1), ("plant_power", 3, left + cabinets[1], z + 1)):
            self.s.stand(f"{name}:south", at + (wide - 1) // 2, 1, front)
        for kind in kinds:
            wide, power = stations.get(kind, (4, 0))
            self.s.stand(f"{kind}:south", left + (wide - 1) // 2, 1, z)
            self.power, left = self.power + power, left + wide
        return left

    def check(self):
        """后来盖的东西没有弄破外壳。"""
        self._air()

    def _air(self):
        """从终端边上灌空气，返回里面的格子；漏出去就报错。"""
        x, y, z = self.terminal
        seen, todo = {(x, y + 1, z)}, [(x, y + 1, z)]
        cells = self.s.cells
        while todo:
            x, y, z = todo.pop()
            assert self.xs[0] < x < self.xs[1] and self.zs[0] < z < self.zs[1] and 0 < y < self.top, f"{self.name} 在 {x} {y} {z} 漏风"
            for at in ((x + 1, y, z), (x - 1, y, z), (x, y + 1, z), (x, y - 1, z), (x, y, z + 1), (x, y, z - 1)):
                if at not in seen and not seals(cells.get(at)):
                    seen.add(at)
                    todo.append(at)
        return seen

    def finish(self, door, per_filter=CELLS_PER_FILTER):
        """`door` 是南墙卷帘门的西边一格；`per_filter` 是一台过滤单元管多少格，洁净要求高就调小。"""
        s, z = self.s, self.zs[1]
        s.box((door - 1, door + 5), (1, 6), z, "plant_column"), s.box((door, door + 4), (1, 5), z, "door_shutter")
        self.terminal = (door - 3, 1, z - 1)
        s.put(*self.terminal, self.key)
        inside = self._air()
        # 屋顶上直接挨着室内空气的格子，均匀挑一些装排风扇和过滤单元。
        spots = [(x, y + 1, k) for x, y, k in inside if s.cells.get((x, y + 1, k)) in ("plant_roof", "plant_housing") and y > 10]
        spots.sort(key=lambda c: (c[0] // 6, c[2], c[0]))
        fans, filters = len(inside) // CELLS_PER_FAN + 1, len(inside) // per_filter + 1
        total = fans + filters
        assert len(spots) >= total, f"{self.name} 屋顶装不下 {total} 台风机"
        for n in range(total):
            s.put(*spots[n * len(spots) // total], "plant_exhaust" if n * fans // total != (n + 1) * fans // total else "plant_filter_t1")
        self.power += filters
        left, x = self.power // PER_PORT + 1, self.xs[1] - 3
        while left:
            near = {x + d for d in (-1, 0, 1)}
            if s.cells.get(self._out("north", x, 1)) != "plant_column" and not any(("north", i) in self.used for i in near):
                s.put(*self._out("north", x, 0), PORT), s.put(*self._out("north", x, 1), CABLE)
                s.put(*self._out("north", x, 2), "creative_source")
                left -= 1
            x -= 2
        print(f"{self.name}：{len(inside)} 格，风机 {fans}，过滤 {filters}，用电 {self.power}")
        return self

    def export(self, tool="gen_campus_car.py"):
        """写成图纸：坐标从西北下角数起；墙外只带上贴着墙的那圈柱子。"""
        (x0, x1), (z0, z1) = self.xs, self.zs
        x0, x1, z0, z1 = x0 - 1, x1 + 1, z0 - 1, z1 + 1
        plan = Site()
        for (x, y, z), key in self.s.cells.items():
            if x0 <= x <= x1 and 0 <= y <= self.top and z0 <= z <= z1 and key != "air":
                rim = x in (x0, x1) or z in (z0, z1)
                if (x, y, z) != self.terminal and (not rim or key == "plant_column"):
                    plan.cells[(x - x0, y, z - z0)] = key
        plan.stands = [(w, x - x0, y, z - z0) for w, x, y, z in self.s.stands if x0 < x < x1 and z0 < z < z1]
        head, body = plan.text(tool).split("\n", 1)
        t = self.terminal
        body = f"last {x1 - x0} {self.top} {z1 - z0}\nterminal {t[0] - x0} {t[1]} {t[2] - z0}\n" + body
        PRINTS.mkdir(parents=True, exist_ok=True)
        (PRINTS / f"{self.name}.txt").write_text(f"{head}\n{body}", encoding="utf-8")
