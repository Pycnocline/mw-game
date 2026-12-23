#!/usr/bin/env python3
"""光伏厂区：`python3 -B tools/gen_campus_solar.py [输出文件]`。

北边两栋厂房把沙做成光伏板：大的光伏厂房和起步用的光伏车间，都通了电、上了料，自己在运转。
两栋的屋顶和南边的地面电站铺满真的光伏板，白天发的电顺着电缆存进东边的电池方阵。
追日塔、车棚、沙堆场和办公楼只是造型。两栋厂房另外各导出一张一键图纸。
"""
import sys
from pathlib import Path

from campus_car_yard import PAVE
from campus_kit import Site
from campus_solar_halls import HALLS, panel_roof
from campus_solar_yard import batteries, carport, field, office, sand_yard, tracker, trunk

TOOL = "gen_campus_solar.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/solar.txt"


def main():
    s = Site()
    s.box((-44, 92), 0, (-80, -4), PAVE)
    s.road((-130, 130), (-3, 4)), s.road((-52, -45), (-90, -4)), s.road((93, 100), (-90, -4)), s.road((-14, -7), (5, 84))
    halls = [build(s) for build in HALLS]
    for hall in halls:
        panel_roof(s, hall.xs, hall.zs, hall.top + 1)
        hall.check()
        hall.export(TOOL)
    field(s, (-4, 100), (14, 82))
    batteries(s, 106, 16)
    # 屋顶的总缆从西北角下来，绕到北墙外往东，再顺着厂区东路南下进电池方阵。
    for hall in halls:
        x, z, y = hall.xs[0] + 3, hall.zs[0], hall.top + 1
        trunk(s, [(x, y, z + 3), (x, y, z), (x, y + 2, z), (x, y + 2, z - 3), (x, 1, z - 3), (x, 1, -84)])
    trunk(s, [(halls[1].xs[0] + 3, 1, -84), (102, 1, -84), (102, 1, 14), (102, 2, 14), (105, 2, 14), (105, 2, 15)])
    trunk(s, [(100, 2, 16), (102, 2, 16), (102, 2, 14)])
    tracker(s, -84, 34)
    office(s, -80, 60), carport(s, -124, 58), sand_yard(s, -100, -72)
    for x in range(-120, 130, 20):
        s.lamp(x, 7, 8)
    for x in range(-126, -50, 9):
        s.tree(x, -12, 6)
    for z in range(12, 84, 12):
        s.tree(-20, z, 5)
    s.view("overview", (-72, 64, 124), (14, 0, -10), 15.0)
    s.view("aerial", (142, 66, 104), (22, 0, -6), 10.5)
    s.view("field", (-12, 12, 88), (46, 1, 34), 16.2)
    s.view("tracker", (-56, 27, 82), (-84, 16, 34), 14.0)
    s.view("hall", (28, 9, -16), (-20, 2, -44), 12.0)
    s.view("casters", (4, 8, -53), (-24, 2, -64), 12.0)
    s.view("press", (26, 6, -15), (0, 2, -25), 12.0)
    s.view("shop", (77, 8, -15), (60, 2, -34), 12.0)
    s.view("roof", (-40, 34, -2), (0, 17, -44), 11.0)
    s.view("batteries", (132, 10, 44), (108, 1, 22), 15.0)
    s.view("dusk", (-40, 40, 110), (50, 6, -10), 17.8)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text(TOOL), encoding="utf-8")
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
