"""Block catalog of the vault network: key, display name, look, accent ramp.

Looks: faced (front, side, top), capped (side, top), cube, glass, lines (connector).
Accent follows the style guide color code: violet storage, cyan processing,
green items, blue fluids, amber power."""

V, G, T, W, A, F, Q, R = "violet", "glow", "tubegreen", "water", "amber", "frost", "quartz", "crystal"

# (key, name, look, accent, usable)
DEVICES = [
    ("hub_core", "枢纽核", "faced", V, True),
    ("rack", "盘架", "faced", V, True),
    ("port_in", "导入口", "faced", T, True),
    ("port_out", "导出口", "faced", T, True),
    ("port_in_fluid", "流体导入口", "faced", W, True),
    ("port_out_fluid", "流体导出口", "faced", W, True),
    ("port_ext", "外部存储接口", "faced", V, True),
    ("port_ext_fluid", "外部流体接口", "faced", W, True),
    ("port_feed", "供料口", "faced", G, True),
    ("port_gate", "隔离口", "faced", V, True),
    ("port_restock", "补货接口", "faced", G, True),
    ("port_signal", "库存信号口", "faced", A, True),
    ("port_toggle", "开关信号口", "faced", A, True),
    ("port_toggle_inv", "反相信号口", "faced", A, True),
    ("sensor_lux", "亮度探测器", "faced", A, False),
    ("term", "终端", "faced", V, True),
    ("term_craft", "合成终端", "faced", G, True),
    ("term_card", "工艺卡编码终端", "faced", G, True),
    ("term_fluid", "流体终端", "faced", W, True),
    ("term_feed", "供料终端", "faced", T, True),
    ("term_roster", "隧道名册终端", "faced", V, True),
    ("term_secure", "权限终端", "faced", R, True),
    ("screen_stock", "库存屏", "faced", V, True),
    ("screen_swap", "兑换屏", "faced", V, True),
    ("assembler", "自动装配台", "faced", G, True),
    ("proc_monitor", "任务监视块", "faced", G, True),
    ("wireless_point", "无线接入点", "faced", V, True),
    ("tunnel_channel", "通道隧道端点", "faced", V, True),
    ("tunnel_item", "物品隧道端点", "faced", T, True),
    ("tunnel_fluid", "流体隧道端点", "faced", W, True),
    ("tunnel_power", "能量隧道端点", "faced", A, True),
    ("tunnel_signal", "信号隧道端点", "faced", R, True),
    ("tunnel_light", "光隧道端点", "faced", Q, True),
    ("spatial_io", "区域封存口", "faced", F, True),
    ("stamper", "压印机", "faced", G, True),
    ("grinder", "晶磨机", "faced", G, True),
    ("charger", "充能器", "faced", A, True),
    ("growth_booster", "晶体催生器", "faced", G, True),
    ("condenser", "物质聚合器", "faced", W, True),
    ("cell_bench", "元件工作台", "faced", V, True),
]
# Multiblock parts: capped looks, tier digits are drawn on the side.
TIERS = [
    ("proc_shell", "处理机壳", "capped", G, False),
    ("spatial_pylon", "区域封存塔", "capped", F, False),
    ("crank", "手摇曲柄", "capped", A, True),
]
for n, (cap, par) in enumerate([(64, 1), (256, 2), (1024, 4), (4096, 8)], 1):
    TIERS.append((f"proc_buffer_t{n}", f"{cap} 件暂存块", "capped", G, False))
    TIERS.append((f"proc_core_t{n}", f"{par} 路处理核", "capped", G, False))
LINES = [("line_light", "轻线", V), ("line_trunk", "干线", V)]
# Dyed lines are placed with the painter and drop the undyed item: (color key, tile ramp).
LINE_COLORS = [("red", "crystal"), ("orange", "amber"), ("yellow", "gold"), ("green", "tubegreen"),
               ("cyan", "glow"), ("blue", "water")]
DYED_LINES = [(f"{key}_{color}", ramp) for key, _, _ in LINES for color, ramp in LINE_COLORS]
ORES = [("ore_resonite", "共振晶矿", Q), ("ore_resonite_charged", "充能共振晶矿", Q)]
# Decor: cube-like families. (stem, name, accent); stairs and slab names are derived.
FAMILIES = [
    ("crystal_block", "共振晶块", Q), ("prism_block", "彩晶块", F),
    ("crystal_ribbed", "竖纹晶块", Q), ("crystal_chiseled", "雕面晶块", Q),
    ("slate", "深岩", "slate"), ("slate_brick", "深岩砖", "slate"), ("slate_tile", "深岩方砖", "slate"),
]
SHAPED = [("stairs", "楼梯"), ("slab", "台阶")]
PLAIN = [
    ("crystal_lamp", "晶灯", Q, 14), ("glass_lit", "辉光玻璃", Q, 10),
    ("panel_lit_dark", "暗色照明板", "hull", 6), ("panel_lit_bright", "亮色照明板", "pearl", 13),
    ("frame", "矩阵框架", "pearl", 0),
]
GLASS = [("glass", "晶格玻璃", "glass")]


def block_keys():
    keys = [d[0] for d in DEVICES + TIERS] + [l[0] for l in LINES] + [o[0] for o in ORES]
    for stem, _, _ in FAMILIES:
        keys += [stem] + [f"{stem}_{s}" for s, _ in SHAPED]
    return ["vault_" + k for k in keys + [p[0] for p in PLAIN] + [g[0] for g in GLASS]]

# 后加的设备单列，接在整张库网表的表尾，旧编号顺序不变。
HIGH_DEVICES = [
    ("bulk_core", "单品巨库控制器", "faced", V, True),
    ("bulk_core_fluid", "单液巨库控制器", "faced", W, True),
    ("bulk_cell", "巨库储量块", "cube", Q, False),
]
