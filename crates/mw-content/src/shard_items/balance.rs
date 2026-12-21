//! 机器配方的暂定平衡表（待平衡，暂定值）。
//!
//! 分片只给出机器名与输入输出，没有能耗和工时。装配时由此表按工位补齐。
//! 参照已有一档配方：能耗恰为工时每 50 毫秒一份乘以功率档，一档设备功率为 1；
//! 如压板 3000 毫秒耗 60，线材拉丝 1000 毫秒耗 20，二档线缆 4000 毫秒耗 80。
//! 所有数值集中在这里，后续平衡只改本文件，不改装配逻辑。

/// 一个工位的暂定参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationBalance {
    /// 工位的物品键，不含 `base:` 前缀。
    pub station: &'static str,
    /// 设备档位。
    pub tier: u8,
    /// 每 50 毫秒消耗的能量份数（功率档）。
    pub power: u32,
    /// 分片未给工时时使用的默认工时，单位毫秒。
    pub default_ms: u64,
}

/// 游戏步长，单位毫秒；能耗按步计。
pub const STEP_MS: u64 = 50;
/// 暂定配方的编号前缀，便于后续整体检索和替换。
pub const PROVISIONAL_PREFIX: &str = "shardm_";

/// 暂定平衡表。未列出的工位不接入。
pub const STATION_BALANCE: &[StationBalance] = &[
    StationBalance {
        station: "crusher",
        tier: 1,
        power: 1,
        default_ms: 4000,
    },
    StationBalance {
        station: "press",
        tier: 1,
        power: 1,
        default_ms: 2500,
    },
    StationBalance {
        station: "former_t1",
        tier: 1,
        power: 1,
        default_ms: 3000,
    },
    StationBalance {
        station: "lathe_t1",
        tier: 1,
        power: 1,
        default_ms: 2000,
    },
    StationBalance {
        station: "wire_drawer_t1",
        tier: 1,
        power: 1,
        default_ms: 1000,
    },
    // 冶炼线的三个工位（分片说明列只给出输入输出的类别，没有数量、工时与功率，全部暂定）。
    // 工位名取该系列最低一档机器的物品键（与压板、车床的做法一致），同系列各档共用一份配方。
    StationBalance {
        station: "washer_t1",
        tier: 1,
        power: 1,
        default_ms: 3000,
    },
    StationBalance {
        station: "separator_t3",
        tier: 3,
        power: 2,
        default_ms: 5000,
    },
    StationBalance {
        station: "furnace_t2",
        tier: 2,
        power: 1,
        default_ms: 4000,
    },
    // 合金炉：同系列各档共用一份配方（分片未给比例与工时，全部暂定）。
    StationBalance {
        station: "alloyer_t1",
        tier: 1,
        power: 1,
        default_ms: 4000,
    },
    // 铸造控制器：熔化、合金、铸造三种工艺共用一个工位（暂定，合金配方与合金炉相同）。
    StationBalance {
        station: "foundry_controller_t3",
        tier: 3,
        power: 2,
        default_ms: 3000,
    },
    // 回收机：同系列各档共用一份拆解表（损耗未声明，暂定）。
    StationBalance {
        station: "recycler_t2",
        tier: 2,
        power: 1,
        default_ms: 3000,
    },
    // 混合机与离心机：同系列各档共用一份配方（比例、工时与功率分片未给，全部暂定）。
    StationBalance {
        station: "mixer_t2",
        tier: 2,
        power: 1,
        default_ms: 3000,
    },
    StationBalance {
        station: "centrifuge_t2",
        tier: 2,
        power: 2,
        default_ms: 4000,
    },
    // 蜂巢离心机一档：分片没给工时与功率，暂定一档功率、6 秒一批（待平衡）。
    StationBalance {
        station: "centrifuge_t1",
        tier: 1,
        power: 1,
        default_ms: 6000,
    },
    // 农业物品机器（分片未给耗时与功率，全部暂定）：锯木台一档功率，晾晒架与织机是手工设备不耗电，纺车一档功率。
    StationBalance {
        station: "sawmill_t1",
        tier: 1,
        power: 1,
        default_ms: 12_000,
    },
    StationBalance {
        station: "drying_rack",
        tier: 0,
        power: 0,
        default_ms: 8_000,
    },
    StationBalance {
        station: "spinner",
        tier: 1,
        power: 1,
        default_ms: 3_000,
    },
    StationBalance {
        station: "loom",
        tier: 0,
        power: 0,
        default_ms: 4_000,
    },
    // 终局机器（分片只给批量与工时，功率全部暂定）：致密压缩机五档、星核燃料合成器六档。
    StationBalance {
        station: "dense_compressor",
        tier: 5,
        power: 4,
        default_ms: 100_000,
    },
    StationBalance {
        station: "star_fuel_synthesizer",
        tier: 6,
        power: 6,
        default_ms: 20_000,
    },
];

/// 查工位的暂定参数。
pub fn station_balance(station: &str) -> Option<&'static StationBalance> {
    STATION_BALANCE.iter().find(|b| b.station == station)
}

/// 配方能耗：工时按步数计，乘功率档。
pub fn energy_for(b: &StationBalance, time_ms: u64) -> u64 {
    time_ms / STEP_MS * u64::from(b.power)
}

/// 高档机器升级配方的零件表（待平衡，暂定值）：档位、铁板、齿轮、电路板。
///
/// 配方为三乘三工作台格：中心放上一档的同类机器，外圈八格放一根本档电缆和七份零件，
/// 因此每档三项之和恒为 7。档位越高，板越少、电路板越多；累计成本另由逐档嵌套的上一档机器带入。
pub const UPGRADE_PARTS: &[(u8, u32, u32, u32)] = &[
    (2, 4, 2, 1),
    (3, 3, 2, 2),
    (4, 2, 2, 3),
    (5, 2, 1, 4),
    (6, 1, 1, 5),
    (7, 1, 0, 6),
];

/// 装配机配方的材料与工时（待平衡，暂定值），用于没有上一档同类机器的机器壳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledCost {
    /// 铁板数。
    pub plates: u32,
    /// 齿轮数。
    pub gears: u32,
    /// 电路板数。
    pub circuits: u32,
    /// 工时，单位毫秒。
    pub time_ms: u64,
}

/// 第 `tier` 档（0 档与 1 档同价）的装配机暂定成本：铁板 2 + 2 档、齿轮 1 + 档、电路板 档、工时 4 秒加每档 1 秒。
pub const fn assembled_cost(tier: u8) -> AssembledCost {
    let t = if tier == 0 { 1 } else { tier as u32 };
    AssembledCost {
        plates: 2 + 2 * t,
        gears: 1 + t,
        circuits: t,
        time_ms: 4000 + 1000 * t as u64,
    }
}

/// 装配机配方能耗：一档装配机每 50 毫秒耗一份，与已有装配机配方一致。
pub const fn energy_for_time(time_ms: u64) -> u64 {
    time_ms / STEP_MS
}

/// 冷却器的暂定参数（待平衡，暂定值）。每块热锭的耗时与冷却液量取自分片
/// `industry-structures-1` 的冷却器条目（5000 毫秒、30 毫升），这里不重复。
pub mod cooler {
    /// 冷却一块热锭期间的功率，单位每秒（待平衡）。
    pub const POWER_PER_S: u64 = 8;
    /// 冷却液输入罐与暖水输出罐的容量，毫升（待平衡）；与 `shell_machines.json` 的罐容一致。
    pub const TANK_ML: u32 = 2000;
    /// 冷却器配方编号起点，避开物品配方与流体配方的编号段。
    pub const RECIPE_BASE: u32 = 200_000;

    /// 第 `tier` 档（2 至 4）冷却器同时冷却的热锭块数，即机器的工位数（待平衡）：二档 1、三档 2、四档 4。
    /// 与 `shell_machines.json` 里三档冷却器的 `slots` 一致。
    pub const fn parallel(tier: u8) -> u32 {
        match tier {
            3 => 2,
            4 => 4,
            _ => 1,
        }
    }
}

/// 暖水回流（暂定，待平衡）：冷却器放出的暖水经流体管送进一档蒸馏釜（`still_t1`），
/// 按 `chem1.json` 的配方 `recover_coolant` 恢复成冷却液，再经管送回冷却器。体积一比一，
/// 不损耗，所以整条循环里冷却液与暖水总量守恒；一批 30 毫升正好是冷却器一块热锭放出的暖水量。数值只在此一处声明，`tests/smelter_balance.rs` 核对数据表。
pub mod warm_return {
    /// 回流配方每批处理的暖水毫升数，也是产出的冷却液毫升数。
    pub const BATCH_ML: u32 = 30;
    /// 回流配方的工时，毫秒。
    pub const TIME_MS: u32 = 1000;
    /// 回流配方的能耗（毫秒制下的总量，与 `chem1.json` 的 `energy` 一致）。
    pub const ENERGY: u32 = 20;
    /// 回流配方所在工位，即一档蒸馏釜。
    pub const STATION: &str = "still_t1";
}

/// 冶炼控制器成形后的暂定炉参数（待平衡，暂定值）。升温、降温、保温与超温奖励取自分片，
/// 由 `mw-machine` 的动态炉温固定实现，这里只给功率、炉衬批数与最低配方温度。
pub mod smelter {
    /// 一档加热功率，单位每秒；每升一档乘 3，与能量口额定功率的档位倍率一致（待平衡）。
    pub const HEAT_POWER_T1: u64 = 20;
    /// 一档每个工位运行时的功率，单位每秒；每升一档乘 3（待平衡）。
    pub const RUN_POWER_T1: u64 = 6;
    /// 配方最低炉温，度（待平衡）。
    pub const RECIPE_DEG: u32 = 1000;
    /// 一批的基础工时，毫秒（待平衡）。
    pub const BATCH_MS: u64 = 4000;
    /// 每块耐火砖支撑的批数，取自分片 `industry-structures-2`。
    pub const BATCHES_PER_BRICK: u64 = 20;
    /// 控制器最高档位，取自蓝图表。
    pub const MAX_TIER: u8 = 4;
    /// 一批消耗的矿石件数（待平衡）。与暂定冶炼配方 `shardm_ore_smelt_*` 的输入比例一致，
    /// 不独立发明比例。
    pub const ORE_PER_BATCH: u32 = 3;
    /// 一批产出的热锭件数（待平衡）。与暂定冶炼配方的主产出一致。
    pub const HOT_PER_BATCH: u32 = 2;
    /// 一批副产的炉渣件数（待平衡）。与暂定冶炼配方的第二产出一致，使每批 3 矿 = 2 热锭 + 1 炉渣，
    /// 物品守恒；批完成时与热锭一同放进出料口。
    pub const SLAG_PER_BATCH: u32 = 1;
    /// 一批消耗的冷却液，毫升（待平衡）。炉衬冷却与排气用的最简版：放行一批时从流体入口口的罐里扣。
    /// 蓝图没有流体口的炉子不要求冷却液。
    pub const COOLANT_ML_PER_BATCH: u32 = 10;
    /// 流体入口口的罐容，毫升（待平衡），与 `shell_machines.json` 的 `port_fluid_in_t1` 一致。
    pub const FLUID_PORT_ML: u32 = 2000;
    /// 一批副产的烟尘件数（待平衡）：批完成时放进排放口；排放口放不下本批就不放行新批。
    /// 没有排放口的炉子不产烟尘（不凭空造物），烟尘物品是分片 `industry-structures-2` 已声明的 `soot`。
    pub const SOOT_PER_BATCH: u32 = 1;
    /// 耗材口与排放口的单种物品容量（待平衡），与 `shell_machines.json` 的 `port_supply`、`port_exhaust` 一致。
    pub const SUPPLY_CAP: u32 = 64;
    /// 炉衬格每种炉衬最多装的件数：装一块就生效，不消耗。
    pub const LINER_SLOT_CAP: u32 = 1;
    /// 炉里一次最多备的耐火砖块数：耗材口里的砖在炉子缺砖前补进炉里，补到这个数为止。
    pub const BRICK_BUFFER: u32 = 1;
    /// 物料入口、出料口的单种物品容量（待平衡），与 `shell_machines.json` 的 `port_item_*` 一致。
    pub const PORT_CAP: u32 = 64;

    /// 第 `tier` 档（1 至 4）的加热功率。
    pub const fn heat_power(tier: u8) -> u64 {
        HEAT_POWER_T1 * 3u64.pow(tier as u32 - 1)
    }

    /// 第 `tier` 档（1 至 4）每个工位的运行功率。
    pub const fn run_power(tier: u8) -> u64 {
        RUN_POWER_T1 * 3u64.pow(tier as u32 - 1)
    }
}
