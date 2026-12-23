"""光伏厂区的两栋厂房：常规片和高效片两条线的光伏厂房，和起步用的光伏车间。两栋都能开工，也各导出一张一键图纸。"""
from campus_car_halls import lights, show_windows
from campus_car_yard import BLUE
from campus_hall import CABLE, Hall, stations
from campus_ship_halls import skylights

KIND = stations("solar")
CAST, SAW, DIFFUSE, PRINT, PRESS = (f"pv_{k}_t5" for k in ("caster", "saw", "diffuser", "printer", "laminator"))
COAT, FINE, BIFACIAL = (f"pv_{k}_t6" for k in ("coater", "printer", "laminator"))
LOAD = "plant_loader"
TERMINAL = "plant_terminal_solar"
# 同一张网里的发电和储能必须同一档，否则接不通：屋顶、地面和电池都用三级。
PANEL = "solar_panel_t3"
# 罐里灌的量够样板连着跑一个多小时。
SUPPLY = 2_000_000
# 洁净度要稳过 60，过滤单元比别的厂密。
CELLS_PER_FILTER = 3000


def panel_roof(s, xs, zs, y):
    """屋顶铺满光伏板，躲开天窗：每三排拼成一道矮脊，电缆藏在脊下，旁边留一格走道；西头一根总缆把各道连起来。

    电缆排成一条条的线，不铺成片：成片的电缆到处是环，几千格就算不动了。"""
    x0, x1 = xs[0] + 3, xs[1] - 3
    lit = {(x, z) for x in range(*xs) for z in range(*zs) if s.cells.get((x, y - 1, z)) == "glass"}
    for z in range(zs[0] + 4, zs[1] - 3, 4):
        s.box((x0, x1), y, z, CABLE)
        for x in range(x0 + 1, x1 + 1):
            for d, up in ((-1, 0), (0, 1), (1, 0)):
                if (x, z + d) not in lit:
                    s.put(x, y + up, z + d, PANEL)
    s.box(x0, y, (zs[0] + 3, zs[1] - 3), CABLE)


def supplies(hall, zs, silver):
    """西墙一排进料口：沙、焦炭、银线、玻璃、铝板。"""
    for z, (item, count) in zip(zs, (("sand", 2048), ("coke", 1024), ("wire_silver", silver), ("glass", 1024), ("plate_aluminum", 1024))):
        hall.feed("west", z, item, count)


def solar_hall(s):
    """光伏厂房：北面六座铸锭炉和三台线切机，中间六台扩散炉、四台镀膜机，南面两条印刷层压线。"""
    xs, zs = (-34, 32), (-72, -12)
    s.hall(xs, zs, 16, accent=BLUE, bay=11, bands=((12, 14),), floor="cleanroom_panel")
    hall = Hall(s, "solar_hall", xs, zs, 17, TERMINAL)
    show_windows(s, xs, zs[1], (2, 9))
    s.trusses(xs, zs, 15, 11)
    skylights(s, xs, zs, 17)
    for z in (-57, -44, -32, -19):
        lights(s, xs, z, 14)
    east = hall.row([CAST] * 3, -31, -61, KIND)
    east = hall.row([CAST] * 3, east + 3, -61, KIND)
    hall.row([SAW] * 3, east + 3, -61, KIND)
    east = hall.row([DIFFUSE] * 3, -31, -48, KIND)
    hall.row([DIFFUSE] * 3, east + 3, -48, KIND)
    hall.row([COAT] * 4, -31, -36, KIND)
    east = hall.row([LOAD, FINE, FINE, BIFACIAL, BIFACIAL], -31, -23, KIND)
    hall.row([LOAD, PRINT, PRESS, PRESS], east + 3, -23, KIND)
    supplies(hall, (-68, -64, -60, -26, -22), 512)
    hall.pour("west", -48, "oxygen", SUPPLY)
    hall.pour("west", -36, "hydrogen", SUPPLY)
    hall.ship("east", -20)
    return hall.finish(door=-4, per_filter=CELLS_PER_FILTER)


def solar_shop(s):
    """光伏车间：常规片每道工序一台。"""
    xs, zs = (52, 80), (-46, -12)
    s.hall(xs, zs, 13, accent="dye_yellow", bay=7, bands=((9, 11),), floor="cleanroom_panel")
    hall = Hall(s, "solar_shop", xs, zs, 14, TERMINAL)
    show_windows(s, xs, zs[1], (2, 7), 9)
    s.trusses(xs, zs, 12, 7)
    skylights(s, xs, zs, 14)
    for z in (-32, -18):
        lights(s, xs, z, 11)
    hall.row([CAST, SAW, DIFFUSE], 55, -35, KIND)
    hall.row([LOAD, PRINT, PRESS], 55, -21, KIND)
    supplies(hall, (-43, -40, -37, -28, -24), 256)
    hall.pour("west", -33, "oxygen", SUPPLY)
    hall.ship("east", -20)
    return hall.finish(door=66, per_filter=CELLS_PER_FILTER)


HALLS = (solar_shop, solar_hall)
