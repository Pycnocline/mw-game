#!/usr/bin/env python3
"""汽车厂区造型：`python3 -B tools/gen_campus_car.py [输出文件]`。

四大车间围成一圈，车身顺时针走：西北冲压，东北焊装，东边三层的涂装，南边最长的总装；
动力总成车间在西边，从侧面喂给总装。车间之间用带窗的空中连廊送车身。
总装南门出来是停车场，再往南是环形试车跑道；设计中心和圆形展厅在大门边上。
车间里摆的是真机器，停车场上是真的整车，其余只是造型。
"""
import sys
from pathlib import Path

from campus_car_yard import BLUE, LAMP, PAVE, WHITE, greens, office, parking, towers, track
from campus_kit import Site

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/car.txt"
SKIN, DARK, METAL = "plant_siding", "plate_casing", "iron_block"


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


def show_windows(s, xs, z, y=(2, 11), bay=12):
    """一面墙上连着的大玻璃，从厂外看得见里面的设备。"""
    for x in range(xs[0] + 2, xs[1] - bay + 2, bay):
        s.box((x, x + bay - 3), y, z, "glass")
        s.box((x - 1, x + bay - 2), y[1] + 1, z, "plant_column")


def lights(s, xs, z, y, skylight=0):
    """一条通长灯带，从桁架上吊下来；`skylight` 给出屋顶高度时，正上方再开一条天窗。"""
    for x in range(xs[0] + 4, xs[1] - 6, 9):
        s.box((x, x + 5), y, z, LAMP)
        s.box(x, (y + 1, y + 2), z, "fence_steel")
        if skylight:
            s.box((x, x + 6), skylight, (z - 1, z + 1), "glass")


def rooftop(s, xs, zs, y, step=(22, 20)):
    """屋顶新风机组：机箱、检修走道和一截风管。"""
    for x in range(xs[0] + 6, xs[1] - 12, step[0]):
        for z in range(zs[0] + 6, zs[1] - 8, step[1]):
            s.box((x, x + 8), (y, y + 3), (z, z + 5), WHITE), s.box((x, x + 8), y + 2, z + 5, BLUE)
            s.box((x + 1, x + 7), y + 4, (z + 1, z + 4), "catwalk_steel")
            s.box((x + 9, x + 12), (y + 1, y + 2), (z + 2, z + 3), METAL), s.box(x + 12, (y, y + 1), (z + 2, z + 3), METAL)


def sawtooth(s, xs, zs, y, tooth=12):
    """锯齿天窗：每个齿南面是竖玻璃，浅色坡面往北斜下去。"""
    for z in range(zs[0] + 1, zs[1] - tooth + 2, tooth):
        top = z + tooth - 1
        for i in range(tooth):
            h = round(5 * i / tooth)
            s.box((xs[0] + 1, xs[1] - 1), y + h, z + i, WHITE)
            for x in xs:
                s.box(x, (y, y + h), z + i, "plant_wall")
        s.box((xs[0] + 1, xs[1] - 1), (y + 1, y + 4), top, "glass"), s.box((xs[0] + 1, xs[1] - 1), y + 5, top, "plant_column")
        for x in range(xs[0] + 12, xs[1], 12):
            s.box(x, (y + 1, y + 5), top, "plant_column")


def crane(s, xs, z, y):
    """车间里的桥式吊车：横梁、小车和吊钩。"""
    s.box((xs[0] + 1, xs[1] - 1), y, (z, z + 1), "dye_yellow")
    x = xs[0] + (xs[1] - xs[0]) // 3
    s.box((x, x + 4), y + 1, (z - 1, z + 2), DARK), s.box(x + 2, (y - 4, y - 1), z, "fence_steel")
    s.box((x + 1, x + 3), y - 5, (z - 1, z + 1), "dye_yellow")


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


# 各种工位的宽度和一条线摆几个；三个一条的要吊料，尽头配一座上下料台。
STATIONS = {"car_press_t4": (5, 3), "car_welder_t4": (5, 3), "car_sprayer_t4": (7, 2), "car_oven_t4": (8, 2),
            "car_engine_line_t4": (6, 2), "car_tyre_press_t4": (4, 2), "car_dash_line_t4": (5, 2),
            "car_final_t4": (6, 3), "truck_final_t4": (8, 3), "digger_final_t4": (8, 3)}


def line(s, block, x, y, z, south=False):
    """以 x 为中心并排摆一条线：几个工位、上下料台，正面站着控制柜和配电柜。"""
    wide, count = STATIONS[block]
    turn = ":south" if south else ""
    row = [(block, wide)] * count + [("plant_loader", 4)] * (count == 3)
    left = x - sum(w for _, w in row) // 2

    def stand(name, w, at, front):
        s.stand(name + turn, at + ((w - 1) // 2 if south else w // 2), y, front)

    front = z + 1 if south else z - 1
    stand("plant_control", 2, left + 1, front), stand("plant_power", 3, left + 4, front)
    for name, w in row:
        stand(name, w, left, z)
        left += w


def press_shop(s):
    """冲压车间：两列冲压线，南面大玻璃；模具码在过道边上。"""
    xs, zs = (-140, -66), (-168, -94)
    s.hall(xs, zs, 20, accent=BLUE, bay=12, bands=((15, 17),), floor="cleanroom_panel")
    show_windows(s, xs, zs[1])
    s.trusses(xs, zs, 19, 12)
    for z in (-164, -148, -126, -108):
        lights(s, xs, z, 13, 21)
    crane(s, xs, -129, 16), crane(s, xs, -150, 16)
    for x in (-126, -104, -82):
        for z in (-156, -136, -114):
            line(s, "car_press_t4", x, 1, z, south=True)
    for x in range(-134, -72, 8):
        s.box((x, x + 4), (1, 2), (-105, -102), DARK), s.box((x + 1, x + 3), 3, (-105, -102), "dye_yellow")
    rooftop(s, xs, zs, 22)
    s.gallery((-148, 6, -132), (-140, 6, -132), SKIN, "plant_window_band", w=5, h=5, leg=0)


def body_shop(s):
    """焊装车间：四条焊装线首尾相接，机械臂成片。"""
    xs, zs = (-44, 84), (-168, -94)
    s.hall(xs, zs, 18, accent="dye_yellow", bay=12, bands=((14, 16),), floor="cleanroom_panel")
    show_windows(s, xs, zs[1])
    s.trusses(xs, zs, 17, 12)
    for z in (-158, -142, -126, -108):
        lights(s, xs, z + 7, 10, 19)
        for x in range(-32, 82, 19):
            line(s, "car_welder_t4", x, 1, z + 4, south=True)
    rooftop(s, xs, zs, 20)


def paint_shop(s):
    """涂装车间：三层高楼，屋顶一整排废气处理机组和烟囱，东西两面有竖向玻璃带。"""
    xs, zs = (112, 170), (-168, -92)
    s.hall(xs, zs, 32, wall=WHITE, accent="dye_red", bay=12, bands=((12, 13), (22, 23), (29, 30)), floor="cleanroom_panel")
    show_windows(s, xs, zs[1], (2, 9), 14)
    for y in (11, 21):
        s.box((xs[0] + 1, xs[1] - 1), y, (zs[0] + 1, zs[1] - 1), "cleanroom_panel")
        for z in range(zs[0] + 10, zs[1] - 4, 14):
            lights(s, xs, z, y - 2)
    for z in (-158, -140, -122, -102):
        for x in (122, 140, 158):
            line(s, "car_sprayer_t4", x, 1, z, south=True)
    for z in (-146, -118, -98):
        for x in (124, 144):
            line(s, "car_oven_t4", x, 12, z, south=True)
    for x in (118, 132, 146, 160):
        s.box((x - 4, x + 5), (34, 39), (-160, -146), WHITE), s.box((x - 4, x + 5), 37, -146, "dye_red")
        s.box((x - 1, x + 2), (40, 41), (-157, -149), METAL)
        s.stack(x, -138, 2, 62, WHITE, "dye_red")
        s.box((x - 1, x + 1), (36, 38), (-145, -140), METAL)
    rooftop(s, xs, (-130, -92), 34, (20, 16))


def powertrain(s):
    """动力总成车间：发动机线和车轮硫化机。"""
    xs, zs = (-172, -128), (-66, 44)
    s.hall(xs, zs, 14, accent="copper_block", bay=11, bands=((10, 12),), floor="cleanroom_panel")
    for z in range(zs[0] + 3, zs[1] - 9, 12):
        s.box(xs[1], (2, 8), (z, z + 9), "glass")
    for z in range(-54, 42, 16):
        line(s, "car_engine_line_t4", -158, 1, z, south=True), line(s, "car_tyre_press_t4", -139, 1, z, south=True)
        lights(s, xs, z + 4, 9, 15)
    rooftop(s, xs, zs, 16, (20, 24))


def final_assembly(s):
    """总装车间：三条总装线，锯齿天窗，南墙整面玻璃。"""
    xs, zs = (-108, 84), (-64, 40)
    s.hall(xs, zs, 16, accent=BLUE, bay=12, bands=((12, 14),), floor="cleanroom_panel")
    show_windows(s, xs, zs[1], (2, 10))
    s.trusses(xs, zs, 15, 12)
    for x in range(-90, 70, 40):
        line(s, "truck_final_t4", x, 1, -52), line(s, "digger_final_t4", x, 1, -28)
    for x in range(-94, 80, 29):
        line(s, "car_final_t4", x, 1, -4), line(s, "car_final_t4", x, 1, 18)
    for x in range(-98, 80, 14):
        line(s, "car_dash_line_t4", x, 1, 31)
    s.box((xs[0] + 1, xs[1] - 1), 17, (zs[0] + 1, zs[1] - 1), "air")
    for z in (-56, -40, -31, -16, -7, 8, 15, 28):
        lights(s, xs, z, 10)
    sawtooth(s, xs, zs, 17)
    for z in (28, 34):
        s.box(xs[1], (1, 6), (z - 2, z + 2), "door_shutter")


def bridges(s):
    """空中连廊：冲压到焊装、焊装到涂装、涂装折回总装、动力总成进总装。里面亮着灯。"""
    def run(a, b, w=6, h=6, leg=14):
        s.gallery(a, b, WHITE, "plant_window_band", w=w, h=h, leg=leg)
        axis = 0 if a[0] != b[0] else 2
        lo, hi = sorted((a[axis], b[axis]))
        for t in range(lo + 2, hi - 1, 5):
            at = [t, a[1] + h - 1, a[2] + w // 2] if axis == 0 else [a[0] + w // 2, a[1] + h - 1, t]
            s.put(*at, LAMP)
    run((-66, 9, -134), (-44, 9, -134))
    run((84, 9, -134), (112, 9, -134))
    run((138, 13, -92), (138, 13, -26))
    run((84, 13, -32), (144, 13, -32))
    run((-128, 8, -14), (-108, 8, -14), leg=0)
    run((-20, 9, -94), (-20, 9, -64))


def main():
    s = Site()
    ground(s)
    for part in (coil_yard, press_shop, body_shop, paint_shop, powertrain, final_assembly, bridges, office, towers, parking, track, greens):
        part(s)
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
