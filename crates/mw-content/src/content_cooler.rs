//! 冷却器的机器配方：每块热锭消耗冷却液、放出同量暖水，产出冷却后的锭（暂定，待设计）。
//!
//! 与 `mw-machine` 的冷却器规则一致：开始一块时才扣冷却液，并为暖水预留位置，完成时暖水入罐。
//! 机器壳是普通工场机器，所以冷却液、暖水可接流体管，热锭与冷却后的锭可接物品管。

use crate::content::{Content, ContentError, CHEM1_JSON};
use crate::data::Tier1;
use crate::shard_items::{cooler_balance, cooler_timing, HOT_INGOTS};
use mw_items::ItemRegistry;
use mw_machine::{FluidIo, Mode, Recipe};
use mw_world::BlockId;

/// 冷却器机器壳的工位键。
pub(crate) const COOLER_STATION: &str = "cooler_t2";

/// 化工表里的流体编号（按键）；冷却液与暖水追加在化工表末尾。
pub fn chem_fluid_id(key: &str) -> Option<u32> {
    let d: Tier1 = serde_json::from_str(CHEM1_JSON).ok()?;
    d.fluids.iter().position(|f| f == key).map(|i| i as u32 + 1)
}

impl Content {
    /// 给冷却器机器壳加上每种热锭一条的配方。`blocks` 是已登记的冷却器方块与其档位。
    pub(crate) fn add_coolers(
        &mut self,
        items: &ItemRegistry,
        blocks: &[(BlockId, u8)],
    ) -> Result<(), ContentError> {
        let bad = |what: &str| ContentError(format!("冷却器配方缺少{what}"));
        let timing = cooler_timing().ok_or_else(|| bad("分片耗时与冷却液量"))?;
        let coolant = chem_fluid_id("coolant").ok_or_else(|| bad("冷却液"))?;
        let warm = chem_fluid_id("warm_water").ok_or_else(|| bad("暖水"))?;
        let item = |key: &str| items.id(key).map(|i| i.0).ok_or_else(|| bad(key));
        for &(block, tier) in blocks {
            let list = self.recipes.entry(block).or_default();
            for (n, (hot, _, cooled)) in HOT_INGOTS.iter().enumerate() {
                list.push(Recipe {
                    id: cooler_balance::RECIPE_BASE + n as u32,
                    min_tier: tier,
                    inputs: vec![(item(hot)?, 1)],
                    outputs: vec![(item(cooled)?, 1)],
                    fluids: FluidIo {
                        inputs: vec![(coolant, timing.coolant_ml)],
                        outputs: vec![(warm, timing.coolant_ml)],
                        source: false,
                    },
                    modes: vec![Mode {
                        duration_ms: timing.ms,
                        power: cooler_balance::POWER_PER_S,
                    }],
                });
            }
        }
        Ok(())
    }
}
