//! 地下流体内容组（`world-underground-fluids`）：抽取机档位、每田稳定的设备编号、
//! 多台抽取机按编号升序结算、读数仪读数，以及流体物品 id 与田内流体名的对应。
//!
//! 单周期产量与储量沿用 [`crate::Ledger`]。全部整数运算，只依赖游戏时间。

use crate::{Field, FieldId, Ledger};
use std::collections::{BTreeMap, BTreeSet};

/// 电动抽取机方块 id，只有能级 2 至 6。
pub fn pump_block_id(tier: u8) -> Option<&'static str> {
    [
        "base:pump_t2",
        "base:pump_t3",
        "base:pump_t4",
        "base:pump_t5",
        "base:pump_t6",
    ]
    .get(usize::from(tier.checked_sub(2)?))
    .copied()
}

/// 气体分离器方块 id，只有能级 3 至 5。
pub fn separator_block_id(tier: u8) -> Option<&'static str> {
    [
        "base:hab_gas_separator_t3",
        "base:hab_gas_separator_t4",
        "base:hab_gas_separator_t5",
    ]
    .get(usize::from(tier.checked_sub(3)?))
    .copied()
}

/// 流体物品 id 对应的田内流体名；不是流体田出产的返回 `None`。
pub fn field_fluid_name(id: &str) -> Option<&'static str> {
    Some(match id {
        "base:fluid_crude" => "crude_oil",
        "base:fluid_gas" => "light_gas",
        "base:fluid_brine" => "fluid_brine",
        "base:fluid_geothermal" => "fluid_geothermal",
        "base:fluid_noble_near" => "fluid_noble_near",
        "base:fluid_noble_far" => "fluid_noble_far",
        "base:fluid_noble_deep" => "fluid_noble_deep",
        _ => return None,
    })
}

/// 抽取底座的编号簿：每块田上的设备编号从 1 起发放，拆除后不回收、不重排，
/// 因此一台设备的编号在它的整个存续期内不变。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pads {
    next: BTreeMap<FieldId, u32>,
    live: BTreeMap<FieldId, BTreeSet<u32>>,
}

impl Pads {
    /// 空编号簿。
    pub fn new() -> Self {
        Self::default()
    }

    /// 在田上放一个底座，返回新设备编号。
    pub fn place(&mut self, field: FieldId) -> u32 {
        let n = self.next.entry(field).or_insert(1);
        let id = *n;
        *n += 1;
        self.live.entry(field).or_default().insert(id);
        id
    }

    /// 拆除底座，返回该编号原先是否存在。
    pub fn remove(&mut self, field: FieldId, number: u32) -> bool {
        self.live
            .get_mut(&field)
            .is_some_and(|set| set.remove(&number))
    }

    /// 田上当前的设备编号，升序。
    pub fn numbers(&self, field: FieldId) -> Vec<u32> {
        self.live
            .get(&field)
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default()
    }
}

/// 结算田上一个周期：设备按编号升序依次抽取，后者看到前者扣减后的储量。
/// 返回 `(设备编号, 产量)`，与传入顺序无关；重复编号只算一次。
pub fn settle_cycle(ledger: &mut Ledger, field: &Field, numbers: &[u32]) -> Vec<(u32, u32)> {
    let order: BTreeSet<u32> = numbers.iter().copied().collect();
    order.into_iter().map(|n| (n, ledger.draw(field))).collect()
}

/// 流体田读数仪的读数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gauge {
    /// 下一个周期的产率。
    pub rate: u32,
    /// 储量占初始储量的千分数，向下取整。
    pub reserve_permille: u32,
    /// 降到维持产量还需要的周期数；已是维持产量为 0。
    pub cycles_to_sustained: u32,
}

/// 读出田的当前产率、储量比例与降到维持产量的预计周期，不改动账本。
pub fn gauge(ledger: &Ledger, field: &Field) -> Gauge {
    let r0 = u64::from(field.reserve.max(1));
    Gauge {
        rate: ledger.peek(field).out,
        reserve_permille: (u64::from(ledger.reserve(field)) * 1000 / r0) as u32,
        cycles_to_sustained: ledger.cycles_until_sustained(field),
    }
}
