"""Item catalog of the vault network (non-block items). Block items are derived
from vault_blocks_data. Shapes are icon silhouettes drawn by pack_vault_icons."""
from vault_blocks_data import F, G, Q, R, T, V, W, A

# (key, name, category, shape, accent, max_stack)
ITEMS = [
    ("resonite", "共振晶", "material", "crystal", Q, 64),
    ("resonite_charged", "充能共振晶", "material", "crystal", G, 64),
    ("prism_crystal", "彩晶", "material", "crystal", F, 64),
    ("resonite_dust", "共振晶粉", "material", "dust", Q, 64),
    ("prism_dust", "彩晶粉", "material", "dust", F, 64),
    ("resonite_seed", "共振晶种", "material", "seed", Q, 64),
    ("resonite_charged_seed", "充能晶种", "material", "seed", G, 64),
    ("prism_seed", "彩晶种", "material", "seed", F, 64),
    ("silicon", "硅板", "material", "plate", "pearl", 64),
    ("stamp_silicon", "硅压模", "material", "die", "pearl", 16),
    ("stamp_path", "路径压模", "material", "die", T, 16),
    ("stamp_count", "计数压模", "material", "die", A, 16),
    ("stamp_orch", "编排压模", "material", "die", G, 16),
    ("stamp_label", "铭牌压模", "material", "die", "quartz", 16),
    ("circuit_path", "路径电路板", "material", "board", T, 64),
    ("circuit_count", "计数电路板", "material", "board", A, 64),
    ("circuit_orch", "编排电路板", "material", "board", G, 64),
    ("proc_path", "路径处理器", "material", "chip", T, 64),
    ("proc_count", "计数处理器", "material", "chip", A, 64),
    ("proc_orch", "编排处理器", "material", "chip", G, 64),
    ("core_form", "成型核心", "material", "core", T, 64),
    ("core_break", "拆解核心", "material", "core", R, 64),
    ("cell_shell", "存储外壳", "material", "shell", "pearl", 64),
    ("cell_screen", "显示元件", "material", "shell", F, 64),
    ("wireless_rx", "无线接收器", "material", "antenna", V, 64),
    ("twin_core", "孪生核", "material", "orb", V, 64),
    ("rcard_blank", "空白工艺卡", "material", "card", "pearl", 64),
    ("rcard_asm", "装配工艺卡", "material", "card", G, 1),
    ("rcard_proc", "加工工艺卡", "material", "card", T, 1),
    ("pass_card", "身份卡", "material", "card", R, 1),
    ("card_basic", "基础卡", "material", "card", "slate", 64),
    ("card_adv", "高级卡", "material", "card", A, 64),
    ("card_speed", "加速卡", "material", "card", G, 64),
    ("card_cap", "容量卡", "material", "card", V, 64),
    ("card_signal", "信号卡", "material", "card", R, 64),
    ("card_invert", "反相卡", "material", "card", "coal", 64),
    ("card_fuzzy", "模糊卡", "material", "card", F, 64),
    ("card_craft", "制作卡", "material", "card", T, 64),
    ("card_range", "增程件", "material", "card", Q, 64),
    ("paint_ball", "染色球", "material", "orb", W, 64),
    ("paint_ball_lit", "光色染色球", "material", "orb", A, 64),
    ("matter_ball", "压缩弹丸", "material", "orb", "slate", 64),
    ("breach_charge", "微型爆破包", "material", "orb", R, 64),
    ("tool_wrench", "线路扳手", "tool", "tool", Q, 1),
    ("tool_probe", "网络检测仪", "tool", "tool", G, 1),
    ("tool_memory", "记忆卡", "tool", "card", V, 1),
    ("tool_painter", "染色器", "tool", "tool", W, 1),
    ("tool_cutter", "晶体切割刀", "tool", "tool", Q, 1),
    ("tool_compass", "矿脉罗盘", "tool", "tool", A, 1),
    ("tool_pocket", "随身终端", "tool", "tool", V, 1),
    ("tool_entropy", "熵变臂", "tool", "tool", R, 1),
    ("tool_cannon", "压缩炮", "tool", "tool", "slate", 1),
    ("tool_staff", "充能手杖", "tool", "tool", G, 1),
    ("pocket_disk", "便携存储盘", "tool", "disk", V, 1),
    ("pocket_disk_fluid", "便携流体盘", "tool", "disk", W, 1),
    ("disk_creative", "创造存储盘", "tool", "disk", R, 1),
]
# Parts and disks by tier: (stem, display, accent, capacity text, tiers)
for n, cap in enumerate(("6,000 件", "48,000 件", "384,000 件", "3,072,000 件"), 1):
    ITEMS.append((f"part_cell_{n}", f"{n} 级存储组件", "material", "part", V, 64))
    ITEMS.append((f"disk_{n}", f"{n} 级存储盘", "tool", "disk", V, 1))
for n, cap in enumerate(("64 升", "512 升", "4,096 升", "32,768 升"), 1):
    ITEMS.append((f"part_tank_{n}", f"{n} 级流体组件", "material", "part", W, 64))
    ITEMS.append((f"disk_fluid_{n}", f"{n} 级流体盘", "tool", "disk", W, 1))
for n, edge in enumerate((4, 10, 24), 1):
    ITEMS.append((f"part_region_{n}", f"{edge}³ 封存组件", "material", "part", F, 64))
    ITEMS.append((f"disk_region_{n}", f"{edge}³ 封存盘", "tool", "disk", F, 1))

# 五至七级单列，生成器接在方块行之后（整张库网表的表尾），旧编号顺序不变；
# 换强调色，图标才分得出来。
HIGH_ITEMS = []
for n, accent in ((5, A), (6, R), (7, G)):
    HIGH_ITEMS.append((f"part_cell_{n}", f"{n} 级存储组件", "material", "part", accent, 64))
    HIGH_ITEMS.append((f"disk_{n}", f"{n} 级存储盘", "tool", "disk", accent, 1))
    HIGH_ITEMS.append((f"part_tank_{n}", f"{n} 级流体组件", "material", "part", accent, 64))
    HIGH_ITEMS.append((f"disk_fluid_{n}", f"{n} 级流体盘", "tool", "disk", accent, 1))

KEYS = ["vault_" + i[0] for i in ITEMS + HIGH_ITEMS]
