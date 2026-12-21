//! 取种、杂交与苗圃：取种机、作物杂交机、定向杂交台、苗圃。

use crate::{inherit_traits, CropTable, Offspring, Traits, TRAIT_MAX};
use mw_genome::{mutate_rows, purpose, Roller, SiteView};

/// 取种机得到的种子性状：0、0、0。
pub const EXTRACTED_TRAITS: Traits = Traits {
    growth: 0,
    fruit: 0,
    resist: 0,
};
/// 杂交机每次消耗的肥料，1/4 份。
pub const BREEDER_FERTILIZER_QUARTERS: u32 = 1;
/// 定向杂交台每次消耗的浓肥，1/4 份（1/2 份）。
pub const SYNTH_FERTILIZER_QUARTERS: u32 = 2;
/// 苗圃每次消耗的水，1/4 份。
pub const NURSERY_WATER_QUARTERS: u32 = 1;

/// 取种机：1 份成熟收获物得 1 个同种种子，性状 0、0、0。
pub fn extract_seed(crop: u16) -> Offspring {
    Offspring {
        crop,
        traits: EXTRACTED_TRAITS,
    }
}

// 杂交机的点数与作物杂交用不同的序号段，避免与场地杂交互相干扰。
struct Rows<'a>(&'a mut dyn Roller);
impl Roller for Rows<'_> {
    fn next(&mut self, p: u32) -> u16 {
        self.0.next(purpose::CROPS | 0x20000 | (p & 0xffff))
    }
}

/// 作物杂交机：按杂交表与数值性状规则得到 1 个子代种子，亲本不消耗。
/// 杂交表没有命中时，子代品种取任一亲本，各一半机会。
pub fn breed(
    t: &CropTable,
    a: (u16, Traits),
    b: (u16, Traits),
    site: &dyn SiteView,
    r: &mut dyn Roller,
) -> Offspring {
    let hit = mutate_rows(&t.mutations, (a.0, b.0), site, &mut Rows(r)).hit;
    let crop = match hit {
        Some(row) => t.mutations.rules[row].result,
        None if r.next(purpose::CROPS | 0x20004) < 5000 => a.0,
        None => b.0,
    };
    Offspring {
        crop,
        traits: inherit_traits(a.1, b.1, r),
    }
}

/// 杂交机消耗肥料后的剩余（1/4 份）；肥料不足返回空。
pub fn breeder_spend(fertilizer_quarters: u32) -> Option<u32> {
    fertilizer_quarters.checked_sub(BREEDER_FERTILIZER_QUARTERS)
}

/// 定向杂交台：品种取杂交表第一条条件满足且亲本相配的行，没有随机；
/// 性状逐项取亲本较大值减 1（不低于 0）。没有对应行时返回空
/// （同种亲本等情形说明列未给，见分片说明）。
pub fn synthesize(
    t: &CropTable,
    a: (u16, Traits),
    b: (u16, Traits),
    site: &dyn SiteView,
) -> Option<Offspring> {
    let rule = t
        .mutations
        .rules
        .iter()
        .find(|r| r.matches((a.0, b.0)) && r.missing(site).is_empty())?;
    let pick = |x: u8, y: u8| x.max(y).saturating_sub(1).min(TRAIT_MAX);
    Some(Offspring {
        crop: rule.result,
        traits: Traits {
            growth: pick(a.1.growth, b.1.growth),
            fruit: pick(a.1.fruit, b.1.fruit),
            resist: pick(a.1.resist, b.1.resist),
        },
    })
}

/// 苗圃能否开工：两棵树苗必须品种不同，且水不少于 1/4 份。
pub fn nursery_ready(sapling_a: &str, sapling_b: &str, water_quarters: u32) -> bool {
    sapling_a != sapling_b && water_quarters >= NURSERY_WATER_QUARTERS
}
