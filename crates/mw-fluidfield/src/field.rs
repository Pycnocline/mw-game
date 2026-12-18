//! 一块流体田的数据和单个周期的产量公式。

/// 一个抽取周期的长度，毫秒。产率、储量恢复都按它计。
pub const CYCLE_MS: u64 = 10_000;
/// 产量降到基础产率的这个百分点（含）以下时，改为维持产量，不再扣储量。
/// 维持产量 = 基础产率的这个百分点，所以流体田不会枯竭。
pub const FLOOR_PERCENT: u32 = 20;
/// 所有设备停抽满这么久，恢复初始储量的 1%。
pub const RECOVER_MS: u64 = 600_000;

/// 田的编号：田格在世界里的网格坐标。同一种子下一块田的编号永远相同。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldId {
    pub x: i64,
    pub z: i64,
}

/// 一块非空的流体田。数值全是毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub id: FieldId,
    /// 流体名称，如 `crude_oil`、`light_gas`。
    pub fluid: String,
    /// 初始储量 R₀。
    pub reserve: u32,
    /// 基础产率 q₀，每个周期的产量。保证 `reserve >= rate >= 5`。
    pub rate: u32,
}

/// 哪里有田。生成器实现它；测试可以用手写的表。
pub trait FieldMap {
    /// 这一列地下属于哪块田。`None` 表示空田或没有田。
    fn field_at(&self, x: i64, z: i64) -> Option<Field>;

    /// 勘测：方块坐标矩形（含边界）里的所有非空田，按编号升序，不重复。
    fn fields_in(&self, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<Field>;
}

/// 一个周期的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cycle {
    /// 这个周期的产量。
    pub out: u32,
    /// 结算后的储量。
    pub reserve: u32,
    /// 这个周期是维持产量（不扣储量）。
    pub sustained: bool,
}

/// 储量为 `reserve` 时一个周期的产量：⌊q₀ × R ÷ R₀⌋，从储量里扣除；
/// 若不高于 ⌊q₀ ÷ 5⌋ 则改为固定的 ⌊q₀ × 20%⌋，不扣储量。
pub fn cycle(f: &Field, reserve: u32) -> Cycle {
    let r0 = u64::from(f.reserve.max(1));
    let q0 = u64::from(f.rate);
    let reserve = reserve.min(f.reserve);
    let raw = (q0 * u64::from(reserve) / r0) as u32;
    let floor = f.rate * FLOOR_PERCENT / 100;
    if raw <= f.rate / 5 {
        return Cycle {
            out: floor,
            reserve,
            sustained: true,
        };
    }
    let out = raw.min(reserve);
    Cycle {
        out,
        reserve: reserve - out,
        sustained: false,
    }
}
