"""造船厂区的两栋厂房：大的造船厂房，和起步用的船台车间。两栋都能开工，也各导出一张一键图纸。"""
from campus_car_halls import lights, rooftop, show_windows
from campus_car_yard import BLUE
from campus_hall import Hall, stations

KIND = stations("ship")
CUT, WELD, PAINT, SCREW, RUDDER, DOCK, OUTFIT = (f"ship_{k}_t4" for k in ("cutter", "welder", "sprayer", "screw", "rudder", "dock", "outfit"))
LOAD = "plant_loader"
TERMINAL = "plant_terminal_ship"


def skylights(s, xs, zs, y):
    """平屋顶上一条条横的天窗，船坞上空不发黑。"""
    for z in range(zs[0] + 6, zs[1] - 4, 11):
        for x in range(xs[0] + 4, xs[1] - 7, 9):
            s.box((x, x + 6), y, (z, z + 2), "glass")


def ship_hall(s):
    """造船厂房：北面切割和焊接，中间涂装和螺旋桨、舵，南面是三段船坞和两段舾装码头。"""
    xs, zs = (-62, -2), (-80, -12)
    s.hall(xs, zs, 22, accent=BLUE, bay=10, bands=((16, 19),), floor="cleanroom_panel")
    hall = Hall(s, "ship_hall", xs, zs, 23, TERMINAL)
    show_windows(s, xs, zs[1], (2, 13))
    s.trusses(xs, zs, 21, 10)
    skylights(s, xs, zs, 23)
    for z in (-64, -47, -21):
        lights(s, xs, z, 18)
    east = hall.row([CUT, CUT, LOAD], -60, -68, KIND)
    hall.row([WELD, WELD, WELD, LOAD], east + 3, -68, KIND)
    east = hall.row([PAINT, PAINT], -60, -51, KIND)
    east = hall.row([SCREW], east + 6, -51, KIND, (0, 2))
    hall.row([RUDDER], east + 6, -51, KIND, (0, 2))
    east = hall.row([DOCK, DOCK, DOCK, LOAD], -60, -26, KIND)
    hall.row([OUTFIT, OUTFIT, LOAD], east + 5, -26, KIND)
    rooftop(s, xs, zs, 24)
    for z, item, n in ((-74, "plate_steel", 2048), (-70, "plate_steel", 2048), (-60, "paint_white", 256), (-56, "copper_plate", 256), (-46, "vehicle_engine", 192), (-42, "vehicle_core", 32)):
        hall.feed("west", z, item, n)
    hall.ship("east", -20)
    return hall.finish(door=-34)


def ship_shop(s):
    """船台车间：每种大工位一个，螺旋桨、舵、发动机和核心用手工做好的送进来。"""
    xs, zs = (24, 62), (-64, -12)
    s.hall(xs, zs, 20, accent="dye_yellow", bay=10, bands=((14, 17),), floor="cleanroom_panel")
    hall = Hall(s, "ship_shop", xs, zs, 21, TERMINAL)
    show_windows(s, xs, zs[1], (2, 11))
    s.trusses(xs, zs, 19, 10)
    skylights(s, xs, zs, 21)
    for z in (-50, -22):
        lights(s, xs, z, 16)
    hall.row([CUT, WELD, LOAD, PAINT], 26, -53, KIND)
    hall.row([DOCK, LOAD, OUTFIT], 28, -26, KIND)
    for z, item, n in ((-50, "plate_steel", 1024), (-46, "paint_white", 64), (-22, "vehicle_engine", 48), (-20, "vehicle_core", 8)):
        hall.feed("west", z, item, n)
    for z, item, n in ((-50, "vehicle_propeller", 8), (-46, "vehicle_fin", 16)):
        hall.feed("east", z, item, n)
    hall.ship("east", -20)
    return hall.finish(door=48)


HALLS = (ship_shop, ship_hall)
