#!/usr/bin/env python3
"""净水厂区：`python3 -B tools/gen_campus_water.py [输出文件]`。

北边两栋厂房把废水变回纯水：大的净水厂房和起步用的净水车间，都通了电、灌了废水，自己在运转。
厂房压出的泥饼顺着管道送进东北角的焚烧发电间，烧出的电存进电池。南边露天的圆池、曝气沟和蛋形消化罐只是造型，
处理好的水从渠道流进河里。两栋厂房另外各导出一张一键图纸。
"""
import sys
from pathlib import Path

from campus_car_yard import PAVE
from campus_kit import Site
from campus_water_halls import HALLS
from campus_water_yard import burner, digesters, ditch, office, outfall, pond

TOOL = "gen_campus_water.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/water.txt"


def main():
    s = Site()
    s.box((-44, 96), 0, (-90, -4), PAVE)
    s.road((-130, 130), (-3, 4)), s.road((-52, -45), (-90, -4)), s.road((97, 104), (-90, -4)), s.road((-14, -7), (5, 60)), s.road((7, 14), (5, 60))
    outfall(s)
    halls = [build(s) for build in HALLS]
    for n, (x, z) in enumerate(((36, 24), (72, 24), (108, 24), (36, 48), (72, 48), (108, 48))):
        pond(s, x, z, 10, ((1, 0), (0, 1), (-1, 0), (0, -1))[n % 4])
    ditch(s, -84, 14)
    digesters(s, -122, -40), office(s, -80, 44), burner(s, halls[1])
    for x in range(-120, 130, 20):
        s.lamp(x, 7, 8)
    for x in range(-126, -50, 9):
        s.tree(x, -12, 6), s.tree(x + 4, -66, 5)
    for hall in halls:
        hall.check()
        hall.export(TOOL)
    s.view("overview", (-70, 62, 118), (20, 0, -20), 16.4)
    s.view("aerial", (150, 74, 84), (30, 0, -20), 9.5)
    s.view("ponds", (22, 12, 58), (66, 1, 30), 16.6)
    s.view("hall", (28, 9, -16), (-20, 2, -44), 12.0)
    s.view("settlers", (6, 8, -53), (-22, 1, -66), 12.0)
    s.view("filters", (-6, 6, -14), (-24, 3, -24), 12.0)
    s.view("shop", (81, 8, -15), (60, 2, -34), 12.0)
    s.view("burner", (57, 5, -87), (63, 3, -77), 10.5)
    s.view("eggs", (-140, 12, -4), (-96, 12, -40), 9.0)
    s.view("dusk", (-40, 40, 104), (60, 6, -20), 18.3)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text(TOOL), encoding="utf-8")
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
