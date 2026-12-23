#!/usr/bin/env python3
"""造船厂区：`python3 -B tools/gen_campus_ship.py [输出文件]`。

南边是港池，露天干船坞从港池往北切进厂区，坞里一艘造到一半的大船，两台跨坞龙门吊吊着分段；
西边的造船厂房从钢板一直做到整船，旁边是起步用的船台车间，两栋都通了电、接了料，自己在运转。
码头边靠着的小船是真的整船，大船、龙门吊和堆场只是造型。两栋厂房另外各导出一张一键图纸。
"""
import sys
from pathlib import Path

from campus_car_yard import PAVE
from campus_kit import Site
from campus_ship_halls import HALLS
from campus_ship_yard import basin, block_yard, dry_dock, goliath, moored, office, plate_yard, rails

TOOL = "gen_campus_ship.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/ship.txt"


def main():
    s = Site()
    s.box((-152, 184), 0, (-92, 29), PAVE)
    s.road((-152, 184), (-100, -93)), s.road((-112, -105), (-92, 10)), s.road((-112, 80), (0, 7)), s.road((10, 17), (-92, -1))
    basin(s), rails(s), dry_dock(s)
    halls = [build(s) for build in HALLS]
    for part in (block_yard, plate_yard, office, moored):
        part(s)
    goliath(s, -46, 20), goliath(s, 2, 14)
    for x in range(-100, 80, 20):
        s.lamp(x, 10, 9)
    for hall in halls:
        hall.check()
        hall.export(TOOL)
    s.view("overview", (-96, 74, 134), (40, 0, -30), 16.4)
    s.view("aerial", (190, 84, 92), (60, 0, -40), 9.5)
    s.view("dock", (92, 12, 26), (108, 6, -50), 10.5)
    s.view("pit", (118, -4, 20), (106, 6, -40), 11.5)
    s.view("hall", (-6, 8, -16), (-50, 5, -40), 12.0)
    s.view("slip", (-58, 9, -18), (-30, 6, -36), 12.0)
    s.view("weld", (-6, 7, -62), (-50, 2, -70), 12.0)
    s.view("shop", (59, 9, -16), (32, 5, -40), 12.0)
    s.view("quay", (4, 14, 78), (-40, 8, 60), 17.0)
    s.view("boats", (76, 6, 74), (30, 1, 56), 17.0)
    s.view("dusk", (-20, 46, 124), (90, 10, -10), 18.3)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text(TOOL), encoding="utf-8")
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
