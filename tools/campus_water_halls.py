"""净水厂区的两栋厂房：大的净水厂房，和起步用的净水车间。两栋都能开工，也各导出一张一键图纸。"""
from campus_car_halls import lights, rooftop, show_windows
from campus_car_yard import BLUE
from campus_hall import Hall, stations
from campus_ship_halls import skylights

KIND = stations("water")
SETTLE, AIR, FILTER, PRESS, BOIL = (f"water_{k}_t4" for k in ("settler", "aerator", "filter", "press", "evaporator"))
TERMINAL = "plant_terminal_water"
# 罐里灌的量够样板连着跑一个多小时。
SUPPLY = 2_000_000


def water_hall(s):
    """净水厂房：北面四座沉淀池和两座蒸发塔，中间两排八座曝气池，南面四组过滤罐和两台压滤机。"""
    xs, zs = (-34, 32), (-72, -12)
    s.hall(xs, zs, 16, accent=BLUE, bay=11, bands=((12, 14),), floor="cleanroom_panel")
    hall = Hall(s, "water_hall", xs, zs, 17, TERMINAL)
    show_windows(s, xs, zs[1], (2, 9))
    s.trusses(xs, zs, 15, 11)
    skylights(s, xs, zs, 17)
    for z in (-56, -43, -32, -18):
        lights(s, xs, z, 14)
    east = hall.row([SETTLE] * 4, -32, -60, KIND)
    hall.row([BOIL] * 2, east + 6, -60, KIND)
    for z in (-47, -35):
        hall.row([AIR] * 4, -32, z, KIND)
    east = hall.row([FILTER] * 4, -32, -22, KIND)
    hall.row([PRESS] * 2, east + 6, -22, KIND)
    rooftop(s, xs, zs, 18)
    for z in (-68, -64):
        hall.pour("west", z, "waste_water", SUPPLY)
    hall.pour("west", -56, "inert_waste_liquid", SUPPLY)
    hall.feed("west", -24, "coke", 1024)
    for z in (-34, -30):
        hall.drain("east", z)
    return hall.finish(door=-4)


def water_shop(s):
    """净水车间：每种池子一座，曝气慢，摆两座。"""
    xs, zs = (52, 84), (-46, -12)
    s.hall(xs, zs, 13, accent="dye_yellow", bay=8, bands=((9, 11),), floor="cleanroom_panel")
    hall = Hall(s, "water_shop", xs, zs, 14, TERMINAL)
    show_windows(s, xs, zs[1], (2, 7), 10)
    s.trusses(xs, zs, 12, 8)
    skylights(s, xs, zs, 14)
    for z in (-32, -18):
        lights(s, xs, z, 11)
    hall.row([SETTLE, FILTER, PRESS], 54, -34, KIND)
    hall.row([AIR, AIR], 54, -20, KIND)
    hall.pour("west", -38, "waste_water", SUPPLY)
    hall.feed("west", -34, "coke", 512)
    hall.drain("east", -36)
    hall.ship("east", -30)
    return hall.finish(door=70)


HALLS = (water_shop, water_hall)
