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
];

/// 查工位的暂定参数。
pub fn station_balance(station: &str) -> Option<&'static StationBalance> {
    STATION_BALANCE.iter().find(|b| b.station == station)
}

/// 配方能耗：工时按步数计，乘功率档。
pub fn energy_for(b: &StationBalance, time_ms: u64) -> u64 {
    time_ms / STEP_MS * u64::from(b.power)
}
