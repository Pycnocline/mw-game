#!/usr/bin/env python3
"""港口厂区：`python3 -B tools/gen_campus_port.py [输出文件]`。

一片港池隔开南北两座码头，各有三台岸桥和一座调度台，同走一号航线。北岸货柜里的货装箱上船，
运到南岸卸下，进柜以后又装下一船运回来，所以货轮一直在两岸之间来回。堆场、集卡、塔楼和仓库只是造型。
"""
import sys
from pathlib import Path

from campus_car_yard import PAVE
from campus_kit import Site
from campus_port_yard import ORANGE, Shore, basin, desk, lighthouse, quay, stacks, tower, truck, warehouse, yard_crane

TOOL = "gen_campus_port.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/port.txt"
CRANES = (-18, 0, 18)
# 北岸柜里开头有的货，够装半船。
GOODS = tuple((item, 512) for item in ("plate_steel", "copper_plate", "plate_plastic", "gear_brass"))


def north(s):
    shore = Shore(s, False)
    quay(shore, CRANES, 150, -130)
    s.box((-133, 153), 0, (-112, -15), PAVE)
    s.road((-133, 153), (-34, -28)), s.road((-133, 153), (-112, -106)), s.road((-60, -54), (-105, -35)), s.road((66, 72), (-105, -35))
    desk(shore, 0, 19, GOODS)
    for left, bays in ((-48, 16), (78, 10)):
        for d in (44, 74):
            stacks(shore, left, d, bays)
    for x, d in ((-20, 44), (36, 44), (8, 74), (96, 44), (120, 74)):
        yard_crane(shore, x, d)
    for x, d, n in ((-100, 7, 1), (-70, 7, 3), (44, 7, 2), (92, 7, 4), (-60, -9, 0), (-90, -14, 5), (30, 29, 4), (-50, 29, 1), (110, 29, 2)):
        truck(shore, x, d, n)
    tower(s, -96, -48)
    warehouse(shore, (-128, -66), (68, 100))
    for x in range(-126, -66, 9):
        s.tree(x, -62, 5, "leaves")


def south(s):
    shore = Shore(s, True)
    quay(shore, CRANES, 130, -150)
    s.box((-133, 153), 0, (242, 300), PAVE)
    s.road((-133, 153), (258, 264))
    home = desk(shore, 0, 19)
    stacks(shore, -140, 42, 12), stacks(shore, -40, 42, 10)
    for x in (-110, -10):
        yard_crane(shore, x, 42)
    for x, d, n in ((-90, 7, 2), (50, 7, 0), (-60, -9, 3), (60, 31, 5)):
        truck(shore, x, d, n)
    warehouse(shore, (46, 122), (40, 68), ORANGE)
    s.product = home


def main():
    s = Site()
    s.routes = []
    basin(s), north(s), south(s)
    lighthouse(s, 152, 114)
    for x, z in ((-70, 60), (-84, 74), (112, 60)):
        s.stand("boat", x, 0, z)
    for x in range(-126, 150, 9):
        s.tree(x, -118, 6, "leaves"), s.tree(x, 306, 6, "leaves")
    s.view("overview", (-74, 40, 92), (10, 6, 4), 16.4)
    s.view("aerial", (150, 96, 120), (0, 0, -20), 9.5)
    s.view("quay", (-52, 7, 15), (8, 11, 24), 16.8)
    s.view("berth", (52, 12, 66), (4, 9, 22), 16.2)
    s.view("hoist", (-4, 5, -6), (4, 9, 26), 11.0)
    s.view("desk", (7, 3, -12), (-4, 2, -22), 11.0)
    s.view("yard", (-52, 16, -36), (20, 6, -64), 16.0)
    s.view("far", (-80, 40, 150), (10, 4, 232), 10.0)
    s.view("strait", (34, 13, 62), (-46, 5, 112), 17.0)
    s.view("dusk", (-70, 22, 66), (6, 10, 8), 18.3)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text(TOOL) + "".join(f"~ {x} {y} {z} {n}\n" for (x, y, z), n in s.routes), encoding="utf-8")
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
