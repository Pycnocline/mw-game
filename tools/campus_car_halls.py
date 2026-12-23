"""汽车厂区的五栋车间：冲压、焊装、涂装、动力总成、总装。

每栋都是一座能开工的厂房：密封外壳、终端、排风扇、过滤单元、能量口和物品出入口齐全，
既是厂区样板里正在运转的那栋，也导出成一张一键图纸。
"""
from campus_car_yard import BLUE, LAMP, WHITE
from campus_hall import Hall, pipe

SKIN, DARK, METAL = "plant_siding", "plate_casing", "iron_block"
GLASS = "glass"
# 各种工位的宽度和一条线摆几个；三个一条的要吊料，尽头配一座上下料台。
STATIONS = {"car_press_t4": (5, 3), "car_welder_t4": (5, 3), "car_sprayer_t4": (7, 2), "car_oven_t4": (8, 2),
            "car_engine_line_t4": (6, 2), "car_tyre_press_t4": (4, 2), "car_dash_line_t4": (5, 2),
            "car_final_t4": (6, 3), "truck_final_t4": (8, 3), "digger_final_t4": (8, 3)}
# 一个工位满载用多少电，跟 `crates/mw-factory-host/src/plants/car.rs` 一致。
POWER = {"car_press_t4": 40, "car_welder_t4": 35, "car_sprayer_t4": 30, "car_oven_t4": 60, "car_engine_line_t4": 30,
         "car_tyre_press_t4": 20, "car_dash_line_t4": 20, "car_final_t4": 40, "truck_final_t4": 40, "digger_final_t4": 40}


def show_windows(s, xs, z, y=(2, 11), bay=12):
    """一面墙上连着的大玻璃，从厂外看得见里面的设备。"""
    for x in range(xs[0] + 2, xs[1] - bay + 2, bay):
        s.box((x, x + bay - 3), y, z, GLASS)
        s.box((x - 1, x + bay - 2), y[1] + 1, z, "plant_column")


def lights(s, xs, z, y, skylight=0):
    """一条通长灯带，从桁架上吊下来；`skylight` 给出屋顶高度时，正上方再开一条天窗。"""
    for x in range(xs[0] + 4, xs[1] - 6, 9):
        s.box((x, x + 5), y, z, LAMP)
        s.box(x, (y + 1, y + 2), z, "fence_steel")
        if skylight:
            s.box((x, x + 6), skylight, (z - 1, z + 1), GLASS)


def rooftop(s, xs, zs, y, step=(22, 20)):
    """屋顶新风机组：机箱、检修走道和一截风管。"""
    for x in range(xs[0] + 6, xs[1] - 12, step[0]):
        for z in range(zs[0] + 6, zs[1] - 8, step[1]):
            s.box((x, x + 8), (y, y + 3), (z, z + 5), WHITE), s.box((x, x + 8), y + 2, z + 5, BLUE)
            s.box((x + 1, x + 7), y + 4, (z + 1, z + 4), "catwalk_steel")
            s.box((x + 9, x + 12), (y + 1, y + 2), (z + 2, z + 3), METAL), s.box(x + 12, (y, y + 1), (z + 2, z + 3), METAL)


def sawtooth(s, xs, zs, y, tooth=12):
    """锯齿天窗：每个齿南面是竖玻璃，浅色坡面往北斜下去。"""
    for z in range(zs[0] + 1, zs[1], tooth):
        top = min(z + tooth - 1, zs[1] - 1)
        for i in range(top - z + 1):
            h = round(5 * i / tooth)
            s.box((xs[0] + 1, xs[1] - 1), y + h, z + i, WHITE)
            if i in (4, 5, 6):  # 坡面上的平天窗，让天光直落到地面
                for x in range(xs[0] + 4, xs[1] - 6, 9):
                    s.box((x, x + 5), y + h, z + i, GLASS)
            for x in xs:
                s.box(x, (y, y + h), z + i, "plant_wall")
        s.box((xs[0] + 1, xs[1] - 1), (y + 1, y + 4), top, GLASS), s.box((xs[0] + 1, xs[1] - 1), y + 5, top, "plant_column")
        for x in range(xs[0] + 12, xs[1], 12):
            s.box(x, (y + 1, y + 5), top, "plant_column")


def crane(s, xs, z, y):
    """车间里的桥式吊车：横梁、小车和吊钩。"""
    s.box((xs[0] + 1, xs[1] - 1), y, (z, z + 1), "dye_yellow")
    x = xs[0] + (xs[1] - xs[0]) // 3
    s.box((x, x + 4), y + 1, (z - 1, z + 2), DARK), s.box(x + 2, (y - 4, y - 1), z, "fence_steel")
    s.box((x + 1, x + 3), y - 5, (z - 1, z + 1), "dye_yellow")


def line(s, hall, block, x, y, z, south=False):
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
    hall.power += count * POWER[block]


def press_shop(s):
    """冲压车间：三排三列冲压线，南面大玻璃；模具码在过道边上。"""
    xs, zs = (-140, -66), (-168, -94)
    s.hall(xs, zs, 20, accent=BLUE, bay=12, bands=((15, 17),), floor="cleanroom_panel")
    hall = Hall(s, "car_press_hall", xs, zs, 21)
    show_windows(s, xs, zs[1])
    s.trusses(xs, zs, 19, 12)
    for z in (-164, -148, -126, -108):
        lights(s, xs, z, 13, 21)
    crane(s, xs, -129, 16), crane(s, xs, -150, 16)
    for x in (-126, -104, -82):
        for z in (-156, -136, -114):
            line(s, hall, "car_press_t4", x, 1, z, south=True)
    for x in range(-134, -72, 8):
        s.box((x, x + 4), (1, 2), (-105, -102), DARK), s.box((x + 1, x + 3), 3, (-105, -102), "dye_yellow")
    rooftop(s, xs, zs, 22)
    for z in (-164, -160, -152, -148, -140, -136, -128, -124, -116, -112, -104, -100):
        hall.feed("west", z, "plate_steel", 2048)
    return hall.finish(door=-104)


def body_shop(s):
    """焊装车间：三排焊装线，机械臂成片。"""
    xs, zs = (-44, 84), (-168, -94)
    s.hall(xs, zs, 18, accent="dye_yellow", bay=12, bands=((14, 16),), floor="cleanroom_panel")
    hall = Hall(s, "car_body_hall", xs, zs, 19)
    show_windows(s, xs, zs[1])
    s.trusses(xs, zs, 17, 12)
    for z in (-150, -129, -108):
        lights(s, xs, z + 5, 10, 19)
        for x in (-28, 4, 36, 68):
            line(s, hall, "car_welder_t4", x, 1, z, south=True)
    rooftop(s, xs, zs, 20)
    return hall.finish(door=20)


def paint_shop(s):
    """涂装车间：三层高楼，底层喷漆，上面两层烘干；屋顶一整排废气处理机组和烟囱，东西两面有竖向玻璃带。"""
    xs, zs = (112, 170), (-168, -92)
    s.hall(xs, zs, 32, wall=WHITE, accent="dye_red", bay=12, bands=((12, 13), (22, 23), (29, 30)), floor="cleanroom_panel")
    hall = Hall(s, "car_paint_hall", xs, zs, 33)
    show_windows(s, xs, zs[1], (2, 9), 14)
    for y in (11, 21):
        s.box((xs[0] + 1, xs[1] - 1), y, (zs[0] + 1, zs[1] - 1), "cleanroom_panel")
        for z in range(zs[0] + 10, zs[1] - 4, 14):
            lights(s, xs, z, y - 2)
        # 东南角的楼梯井，三层的空气也从这里连通。
        s.box((xs[1] - 5, xs[1] - 1), y, (zs[1] - 5, zs[1] - 1), "air")
    s.box(xs[1] - 1, (1, 22), zs[1] - 2, "catwalk_ladder_steel")
    for z in (-158, -145, -122, -102):  # 烟囱从 -140 到 -136 一直落到地面，要让开
        for x in (122, 140, 158):
            line(s, hall, "car_sprayer_t4", x, 1, z, south=True)
    for y in (12, 22):
        for z in (-146, -122, -100):
            for x in (124, 146):
                line(s, hall, "car_oven_t4", x, y, z, south=True)
    for x in (118, 132, 146, 160):
        s.box((x - 4, x + 5), (34, 39), (-160, -146), WHITE), s.box((x - 4, x + 5), 37, -146, "dye_red")
        s.box((x - 1, x + 2), (40, 41), (-157, -149), METAL)
        s.stack(x, -138, 2, 62, WHITE, "dye_red")
        s.box((x - 1, x + 1), (36, 38), (-145, -140), METAL)
    rooftop(s, xs, (-130, -92), 34, (20, 16))
    for x in (118, 122, 128):
        hall.feed("north", x, "paint_white", 2048)
    return hall.finish(door=154)


def powertrain(s):
    """动力总成车间：八排发动机线和车轮硫化线。"""
    xs, zs = (-172, -128), (-66, 44)
    s.hall(xs, zs, 14, accent="copper_block", bay=11, bands=((10, 12),), floor="cleanroom_panel")
    hall = Hall(s, "car_power_hall", xs, zs, 15)
    for z in range(zs[0] + 3, zs[1] - 9, 12):
        s.box(xs[1], (2, 8), (z, z + 9), GLASS)
    for z in range(-56, 40, 13):
        line(s, hall, "car_engine_line_t4", -158, 1, z, south=True), line(s, hall, "car_tyre_press_t4", -139, 1, z, south=True)
        lights(s, xs, z + 4, 9, 15)
    rooftop(s, xs, zs, 16, (20, 24))
    goods = ["plate_steel"] * 5 + ["copper_plate"] * 2 + ["gear_brass", "plate_rubber", "plate_rubber"]
    for n, key in enumerate(goods):
        hall.feed("west", -62 + 11 * (n // 2) + 5 * (n % 2), key, 2048)
    return hall.finish(door=-150)


def final_assembly(s):
    """总装车间：三种车的总装线，锯齿天窗，南墙整面玻璃；驾驶舱在南墙里侧就地装好。"""
    xs, zs = (-108, 84), (-64, 40)
    s.hall(xs, zs, 16, accent=BLUE, bay=12, bands=((12, 14),), floor="cleanroom_panel")
    hall = Hall(s, "car_final_hall", xs, zs, 22)
    show_windows(s, xs, zs[1], (2, 10))
    s.trusses(xs, zs, 15, 12)
    for x in range(-90, 70, 40):
        line(s, hall, "truck_final_t4", x, 1, -52), line(s, hall, "digger_final_t4", x, 1, -28)
    for x in range(-94, 80, 29):
        line(s, hall, "car_final_t4", x, 1, -4), line(s, hall, "car_final_t4", x, 1, 18)
    for x in range(-92, 80, 26):
        line(s, hall, "car_dash_line_t4", x, 1, 32)
    s.box((xs[0] + 1, xs[1] - 1), 17, (zs[0] + 1, zs[1] - 1), "air")
    for z in (-56, -40, -31, -16, -7, 8, 15, 28):
        # 过道上方的灯吊低些，锯齿屋顶的天光照不到地面。
        lights(s, xs, z, 7 if z in (-40, -16, 8) else 10)
    sawtooth(s, xs, zs, 17)
    # 最后一齿的玻璃立在南墙里侧，墙顶那一格要密封，色带挪到上面。
    s.box(xs, 17, zs[1], "plant_wall"), s.box(xs, 18, zs[1], BLUE)
    for z in (28, 34):
        s.box(xs[1], (1, 6), (z - 2, z + 2), "door_shutter")
    goods = ["control_board_t3", "battery_pack_t1", "plate_plastic", GLASS, GLASS, GLASS]
    for n, key in enumerate(goods):
        hall.feed("north", -90 + 12 * n, key, 2048)
    hall.ship("south", 62)
    return hall.finish(door=-10)


def links(s):
    """空中连廊和里面的管道：冲压到焊装、焊装到涂装、涂装折回总装、动力总成进总装。"""
    def run(a, b, w=6, h=6, leg=14):
        s.gallery(a, b, WHITE, "plant_window_band", w=w, h=h, leg=leg)
        axis = 0 if a[0] != b[0] else 2
        lo, hi = sorted((a[axis], b[axis]))
        for t in range(lo + 2, hi - 1, 5):
            at = [t, a[1] + h - 1, a[2] + w // 2] if axis == 0 else [a[0] + w // 2, a[1] + h - 1, t]
            s.put(*at, LAMP)
    # 廊子只搭到墙外一格，墙还是整面的，两头各留一个出入口。
    run((-65, 9, -134), (-45, 9, -134))
    run((85, 9, -134), (111, 9, -134))
    run((138, 13, -91), (138, 13, -26))
    run((85, 13, -32), (144, 13, -32))
    run((-127, 8, -14), (-109, 8, -14), leg=0)
    run((-20, 9, -93), (-20, 9, -65))
    pipe(s, [(-66, 10, -131), (-44, 10, -131)])
    pipe(s, [(84, 10, -131), (112, 10, -131)])
    pipe(s, [(141, 14, -92), (141, 14, -29), (84, 14, -29)])
    pipe(s, [(-128, 9, -11), (-108, 9, -11)])


HALLS = (press_shop, body_shop, paint_shop, powertrain, final_assembly)
