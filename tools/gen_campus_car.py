#!/usr/bin/env python3
"""汽车厂区造型：`python3 -B tools/gen_campus_car.py [输出文件]`。

四大车间围成一圈，车身顺时针走：西北冲压，东北焊装，东边三层的涂装，南边最长的总装；
动力总成车间在西边，从侧面喂给总装。车间之间用带窗的空中连廊送车身。
总装南门出来是停车场，再往南是环形试车跑道；设计中心和圆形展厅在大门边上。
车间里的机器通了电、接了料，从钢板一直做到整车；停车场上是真的整车，其余只是造型。
五栋车间另外各导出一张一键图纸，见 `campus_hall.py`。
"""
import sys
from pathlib import Path

from campus_car_halls import DARK, HALLS, METAL, links
from campus_car_yard import PAVE, greens, office, parking, towers, track
from campus_kit import Site

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/car.txt"


def ground(s):
    """厂内道路把几座车间隔开，车间四周铺水泥，其余留草地。"""
    s.box((-186, 186), 0, (-176, 62), PAVE)
    for z in ((-84, -76), (54, 62)):
        s.road((-186, 186), z)
    s.road((-186, -178), (-176, 188)), s.road((178, 186), (-176, 188)), s.road((-60, -53), (-176, -85))
    s.road((-186, 186), (-184, -177))
    s.road((92, 99), (-75, 53)), s.road((-122, -115), (-75, 53))
    for x in range(-172, 178, 20):
        s.lamp(x, -74, 9), s.lamp(x, 52, 9)


def coil_yard(s):
    """钢卷库：一排排立着的钢卷，头上一台龙门吊。"""
    xs, zs = (-172, -148), (-168, -96)
    for x in xs:
        for z in range(zs[0], zs[1] + 1, 12):
            s.box(x, (1, 12), z, "plant_column")
        s.box(x, 13, zs, "dye_yellow")
    for z in range(zs[0] + 5, zs[1] - 3, 8):
        for x in range(xs[0] + 4, xs[1] - 3, 7):
            for i in range(-2, 3):
                for j in range(-2, 3):
                    if 2 <= i * i + j * j <= 6:
                        s.box(x + i, 3 + j, (z, z + 3), METAL)
    z = -134
    s.box(xs, (14, 16), (z, z + 1), "dye_yellow"), s.box(xs, (14, 16), (z + 5, z + 6), "dye_yellow")
    s.box((-163, -158), (17, 19), (z, z + 6), DARK), s.box(-160, (7, 16), z + 3, "fence_steel")
    s.box((-162, -158), (5, 6), (z + 2, z + 4), "dye_yellow")


def main():
    s = Site()
    ground(s)
    coil_yard(s)
    halls = [build(s) for build in HALLS]
    links(s)
    for hall in halls:
        hall.export()
    for part in (office, towers, parking, track, greens):
        part(s)
    for hall in halls:
        hall.check()
    s.view("overview", (-120, 104, 196), (16, 0, -30), 16.4)
    s.view("aerial", (212, 100, 96), (0, 0, -60), 9.5)
    s.view("press", (-68, 9, -124), (-126, 5, -138), 12.0)
    s.view("body", (81, 8, -120), (-20, 2, -136), 12.0)
    s.view("bridge", (86, 30, -30), (132, 24, -110), 16.6)
    s.view("final", (81, 7, 11), (-60, 3, 4), 12.0)
    s.view("line", (60, 5, 11), (30, 3, 19), 12.0)
    s.view("towers", (100, 8, -12), (142, 24, -60), 18.4)
    s.view("showroom", (118, 7, 47), (142, 5, 32), 18.2)
    s.view("parking", (-30, 16, 62), (60, 0, 90), 16.8)
    s.view("track", (-14, 12, 124), (70, 2, 128), 16.8)
    s.view("dusk", (-110, 60, 120), (30, 6, -20), 18.25)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text("gen_campus_car.py"), encoding="utf-8")
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
