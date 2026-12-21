//! 催化熔炉的结构件：加热线圈、汇聚阵列、再生槽、残液排放阀与订单预览面板。

use crate::catalyst::{Forge, Mode, Preview};

/// 每台再生槽每秒还原的毫升数。
pub const REGEN_ML_PER_S: u64 = 100;
/// 加热线圈的等级范围。
pub const COIL_TIERS: std::ops::RangeInclusive<u8> = 6..=7;

/// 线圈等级对应的催化液档位上限；等级不在 6 到 7 返回 `None`（提议：档位上限等于线圈等级）。
pub fn coil_cap(coil_tier: u8) -> Option<u8> {
    COIL_TIERS.contains(&coil_tier).then_some(coil_tier)
}

/// 配方所需催化液档位是否在线圈上限以内。
pub fn coil_allows(coil_tier: u8, catalyst_tier: u8) -> bool {
    coil_cap(coil_tier).is_some_and(|cap| catalyst_tier <= cap)
}

/// 控制器开工时锁定模式：有汇聚阵列才能选汇聚；有在制批次时拒绝。
pub fn lock_mode(forge: &mut Forge, mode: Mode, converge_array: bool) -> bool {
    forge.converge_array = converge_array;
    forge.set_mode(mode)
}

/// `units` 台再生槽在 `ms` 毫秒内最多还原的毫升数。
pub fn regen_capacity_ml(units: u32, ms: u64) -> u64 {
    units as u64 * REGEN_ML_PER_S * ms / 1000
}

/// 订单预览面板的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    /// 每批催化液，毫升。
    pub cost_ml: u64,
    /// 每批返还（残液产出），毫升。
    pub residue_ml: u64,
    /// 每批净损耗，毫升。
    pub net_loss_ml: u64,
    /// 再生槽负荷，千分之几：满并行时每秒残液产出 ÷ 再生槽每秒能力；没有再生槽为 `None`，超过 1000 即跟不上。
    pub regen_load_permille: Option<u32>,
    /// 向前模拟的结果：哪几批会等待、全部完工的时刻。
    pub preview: Preview,
}

/// 生成 `batches` 批订单的预览面板。
pub fn panel(forge: &Forge, batches: u32) -> Panel {
    let m = forge.mode;
    let per_s = forge.cap() as u64 * m.residue_ml() * 1000 / forge.batch_ms as u64;
    let cap = forge.regen_units as u64 * REGEN_ML_PER_S;
    Panel {
        cost_ml: m.cost_ml(),
        residue_ml: m.residue_ml(),
        net_loss_ml: m.net_loss_ml(),
        regen_load_permille: (cap > 0).then(|| (per_s * 1000 / cap) as u32),
        preview: forge.preview(batches),
    }
}

/// 残液排放阀（提议）：把残液手动放进空罐或空瓶，不销毁。目标非空或容量为 0 时不动，
/// 返回实际放出的毫升数（取残液量与目标容量的较小者）。
pub fn drain_residue(forge: &mut Forge, dest_cap_ml: u64, dest_empty: bool) -> u64 {
    if !dest_empty {
        return 0;
    }
    let moved = forge.residue_ml.min(dest_cap_ml);
    forge.residue_ml -= moved;
    moved
}
