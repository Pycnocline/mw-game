#!/usr/bin/env python3
"""芯片厂区造型：`python3 -B tools/gen_campus_silicon.py [输出文件]`。

北边一座能沿参观廊走进去的大晶圆厂房，东边锯齿顶封装厂，中间隔着水院；
西边是拉晶塔、纯水站和气罐区，管廊把它们连起来。
"""
import sys
from pathlib import Path

from campus_kit import Site

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/silicon.txt"
FAB_X, FAB_Z, FAB_H = (-60, 60), (-70, -14), 20


def ground(s):
    s.box((-124, 150), 0, (-92, 86), "grass")
    s.box((-66, 132), 0, (-78, -8), "vault_slate_tile")
    s.road((-124, 150), (52, 60))
    s.road((-124, 150), (-88, -82))
    s.road((-76, -70), (-81, 51))
    s.road((138, 144), (-81, 51))
    for x in range(-116, 148, 16):
        s.lamp(x, 50), s.lamp(x, 62)
    for i, x in enumerate(range(-112, 146, 11)):
        s.tree(x, 68 + i % 3 * 2, 5 + i % 2, ("leaves_maple", "leaves_golden", "leaves_birch")[i % 3], "log_birch")


def tool_bay(s, x, z, light, face):
    """一台大型工艺设备：白机身压黑底座，一侧玻璃舱里透出工作光，尾部是真正的控制方块。"""
    s.box((x, x + 7), 2, (z, z + 4), "plate_casing")
    s.box((x, x + 7), (3, 6), (z, z + 4), "plant_housing")
    s.box((x, x + 4), 7, (z + 1, z + 3), "plant_housing")
    s.box((x + 5, x + 6), (7, 8), (z + 1, z + 3), "vault_proc_shell")
    for side, inner in ((z + 4, z + 3), (z, z + 1)):
        s.box((x + 1, x + 4), (4, 5), side, "plant_glass")
        s.box((x + 1, x + 4), (4, 5), inner, light)
        s.box(x + 6, (3, 4), side, face)
        s.box((x, x + 7), 6, side, "vault_frame")
    s.put(x, 8, z + 2, "exp_lamp_on")


def fab(s):
    s.hall(FAB_X, FAB_Z, FAB_H, wall="marble", accent="vault_prism_block", bay=10, bands=((14, 16),), base="vault_slate_brick",
           column="plant_wall", floor="floor_grate")
    s.box((-59, 59), 1, (-69, -24), "tile_ceramic")
    # 南墙前是两层高的参观廊：外面整面玻璃，里面一道玻璃墙看洁净室。
    s.box((-58, 58), (2, 11), -14, "plant_glass")
    for x in range(-60, 61, 5):
        s.box(x, (1, 12), -14, "plant_column")
    s.box((-58, 58), (2, 11), -23, "plant_glass")
    s.box((-59, 59), 12, (-22, -15), "plant_housing")
    s.box((-59, 59), 1, (-22, -15), "plant_housing")
    s.box((-59, 59), 11, -18, "vault_panel_lit_bright")
    for x in range(-50, 51, 20):
        s.box((x, x + 3), 2, -16, "dirt"), s.box((x, x + 3), 3, -16, "leaves_citrus")
    # 黄光区：琥珀玻璃隔出内层房间。
    s.box((-22, 34), (2, 11), (-62, -30), "air")
    for z in (-62, -30):
        s.box((-22, 34), (2, 11), z, "reinforced_glass_t3")
    for x in (-22, 34):
        s.box(x, (2, 11), (-62, -30), "reinforced_glass_t3")
    s.box((-22, 34), 12, (-62, -30), "plant_housing")
    s.box((-21, 33), 1, (-61, -31), "tile_ceramic")
    for z in range(-59, -31, 5):
        s.box((-20, 32), 11, z, "vault_lamp_lit")
    for x in range(-19, 30, 10):
        for z in (-58, -49, -39):
            tool_bay(s, x, z, "deco_crystal_lamp", "wafer_stepper_t5")
    # 两侧：刻蚀与镀膜，白光。
    for x0, x1, color in ((-57, -27, "deco_resolver_ring_lamp"), (39, 57, "vault_crystal_lamp")):
        for x in range(x0, x1 - 6, 10):
            for z in (-64, -55, -46, -37, -29):
                tool_bay(s, x, z, color, "wafer_saw_t5")
    s.lights((-59, -23), (-69, -24), 13), s.lights((35, 59), (-69, -24), 13)
    # 吊顶、天车轨道与晶圆盒。
    s.box((-59, -23), 14, (-69, -24), "plant_wall"), s.box((35, 59), 14, (-69, -24), "plant_wall")
    for z in (-53, -44, -34):
        s.box((-58, -24), 12, z, "metal_block"), s.box((36, 58), 12, z, "metal_block")
        for x in list(range(-55, -26, 9)) + [41, 52]:
            s.box((x, x + 1), (10, 11), z, "dye_orange")
    s.trusses(FAB_X, FAB_Z, FAB_H)
    # 屋顶：风机阵、排气管束、女儿墙内检修道。
    s.vents((-54, 54), (-64, -38), FAB_H + 2)
    for x in range(-50, 52, 12):
        s.box((x, x + 1), (FAB_H + 2, FAB_H + 11 + (x // 12) % 3 * 2), (-31, -30), "panel")
        s.box((x, x + 1), FAB_H + 8, (-31, -30), "vault_prism_block")
        s.box((x, x + 1), FAB_H + 2, (-38, -32), "panel")
    # 正门：挑出的雨棚和发光标识带。
    s.door(-4, -14, 9, 5)
    s.door(-3, -23, 7, 4, key="cleanroom_door")
    s.box((-14, 14), 8, (-13, -5), "marble"), s.box((-14, 14), 9, (-13, -5), "plant_roof")
    s.box((-14, 14), 8, -5, "vault_panel_lit_bright")
    for x in (-13, 13):
        s.box(x, (1, 7), -6, "deco_quartz_pillar")


def crystal_tower(s):
    """拉晶塔：一条通高玻璃缝里看得见发光的晶棒。"""
    x, z = -100, -40
    s.hall((x - 9, x + 9), (z - 9, z + 9), 44, wall="marble", accent="vault_prism_block", bay=6, bands=(), column="plant_wall")
    s.box((x - 2, x + 2), (2, 42), z + 9, "plant_glass")
    s.box((x - 2, x + 2), (2, 42), z - 9, "plant_glass")
    s.box((x - 1, x + 1), (4, 34), (z - 1, z + 1), "deco_crystal_block")
    s.box((x - 2, x + 2), (1, 4), (z - 2, z + 2), "smelter_chamber_lit")
    s.box((x - 2, x + 2), (35, 38), (z - 2, z + 2), "metal_block")
    for y in range(6, 42, 7):
        s.ring(x, z, 6, y, "catwalk_steel", 2)
        s.ring(x, z, 8, y + 5, "vault_panel_lit_bright")
    s.box((x - 5, x + 5), (45, 50), (z - 5, z + 5), "plant_wall")
    s.box((x - 5, x + 5), 48, (z - 5, z + 5), "vault_prism_block")
    s.box(x, (51, 60), z, "fence_steel"), s.put(x, 61, z, "vault_line_light_red")


def utilities(s):
    # 纯水站：四座圆池加泵房。
    for i, (cx, cz) in enumerate(((-112, 4), (-94, 4), (-112, 24), (-94, 24))):
        s.disc(cx, cz, 7, (0, 3), "concrete"), s.disc(cx, cz, 6, (1, 3), "water")
        s.box((cx - 7, cx + 7), 4, cz, "catwalk_steel"), s.box(cx, (2, 5), cz, "metal_block")
    # 气罐区：竖罐与球罐，颜色分气体。
    for i, color in enumerate(("vault_prism_block", "dye_orange", "dye_blue", "dye_yellow")):
        s.tank(-116 + i * 9, -68, 3, 16, "marble", color)
    for i, color in enumerate(("vault_prism_block", "dye_orange")):
        cx = -114 + i * 16
        for dx, dz in ((-5, -5), (5, -5), (-5, 5), (5, 5)):
            s.box(cx + dx, (1, 8), -16 + dz, "plant_column")
        s.sphere(cx, 10, -16, 6, "marble", color)
    s.pipe_rack((-84, -68), (-84, 30), 7, ["vault_prism_block", "panel", "copper_block", "dye_blue", "panel", "dye_yellow"])
    for z in (-60, -30, 4):
        s.pipe_rack((-104, z), (-61, z), 7, ["vault_prism_block", "panel", "copper_block", "dye_blue"])


def packaging(s):
    """封装厂：锯齿天窗朝北，山墙全玻璃，里面四条长线。"""
    xs, zs = (76, 130), (-72, 32)
    s.hall(xs, zs, 12, wall="plant_wall", accent="dye_orange", bay=8, bands=((3, 6),), parapet=0, floor="tile_ceramic")
    for z in range(zs[0], zs[1] - 7, 8):
        for d in range(8):
            y = 13 + (7 - d) * 5 // 7
            s.box(xs, y, z + d, "plant_roof")
            for x in xs:
                s.box(x, (13, y), z + d, "plant_wall")
            s.box((xs[0] + 1, xs[1] - 1), (13, y - 1), z + d, "air")
        s.box((xs[0] + 1, xs[1] - 1), (13, 17), z, "plant_glass")
    s.box((80, 126), (2, 10), zs[1], "plant_glass")
    for x in range(80, 127, 6):
        s.box(x, (2, 11), zs[1], "plant_column")
    for i, x in enumerate((82, 94, 106, 118)):
        s.box((x, x + 1), 1, (-66, 26), "metal_block"), s.box((x + 2, x + 2), 1, (-66, 26), "stripe_floor")
        for j, z in enumerate(range(-64, 22, 10)):
            color = ("deco_resolver_ring_lamp", "vault_glass_lit", "deco_crystal_lamp")[j // 3]
            s.box((x - 1, x + 2), (2, 5), (z, z + 5), "plant_housing"), s.box((x - 1, x + 2), 2, (z, z + 5), "plate_casing")
            s.box((x - 1, x + 2), 4, (z + 1, z + 4), color), s.box((x - 1, x + 2), 4, z + 5, "assembler")
            s.box((x, x + 1), 6, (z + 1, z + 3), "vault_proc_shell"), s.put(x, 7, z + 2, "exp_lamp_on")
        for z in range(-57, 26, 10):
            s.box((x, x + 1), 2, (z, z + 1), "copper_block")
    s.lights(xs, zs, 12, step=(12, 8))
    s.trusses(xs, zs, 11, step=9, depth=1)
    s.door(100, zs[1], 7, 5)
    # 空中连廊把裸片从晶圆厂送过来。
    s.gallery((61, 13, -44), (75, 13, -44), "marble", "plant_glass", w=6, h=5, leg=0)


def court(s):
    """水院与办公楼。"""
    s.box((-58, 60), 0, (-4, 44), "vault_slate_tile")
    s.box((-46, 46), 0, (2, 26), "deco_quartz_block"), s.box((-45, 45), 0, (3, 25), "water")
    s.box((-46, 46), -1, (2, 26), "vault_prism_block")
    s.box((-4, 4), 0, (0, 28), "marble")
    for x in range(-40, 42, 16):
        s.put(x, 0, 14, "vault_crystal_lamp")
    # 池中一枚立着的晶圆：细格纹圆盘。
    for i in range(-9, 10):
        for j in range(-9, 10):
            if i * i + j * j <= 84 and j > -9:
                grid = i % 3 == 0 or j % 3 == 0
                rim = i * i + j * j > 66
                s.put(-26 + i, 11 + j, 14, "metal_block" if rim else "vault_prism_block" if grid else "deco_crystal_block")
    s.box((-29, -23), (0, 2), (13, 15), "deco_quartz_chiseled")
    for i, x in enumerate(range(-52, 58, 9)):
        s.tree(x, 36, 5, ("leaves_maple", "leaves_golden")[i % 2], "log_birch")
        s.box((x - 1, x + 1), 0, (35, 37), "grass")


def main():
    s = Site()
    for part in (ground, court, fab, crystal_tower, utilities, packaging):
        part(s)
    s.view("overview", (-112, 50, 84), (24, 0, -26), 15.8)
    s.view("court", (34, 5, 29), (-20, 13, -16), 17.2)
    s.view("gallery", (-52, 4, -18), (20, 5, -27), 11.0)
    s.view("litho", (31, 5, -42), (-10, 5, -43), 11.0)
    s.view("packaging", (100, 8, 28), (99, 4, -30), 11.0)
    s.view("tower", (-78, 16, 0), (-101, 27, -40), 18.3)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(s.text("gen_campus_silicon.py"), encoding="utf-8")
    print(out, len(s.cells), out.stat().st_size)


if __name__ == "__main__":
    main()
