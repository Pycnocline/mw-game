//! 作物架杂交与种子性状：空架立在耕地上，两株以上相邻的成熟作物会在架上长出后代。
//! 后代的三项性状取双亲平均再加漂移；收获得到的种子带着性状，种下去保持不变。

use super::crops::{crop_of_block, FieldCrop};
use super::data::{cell_arg, CROP_STICK_BLOCK};
use super::rules::FarmHost;
use super::site::pos_of;
use mw_crops::{Traits, WILD_TRAITS};
use mw_world::BlockPos;

/// 种子物品上记性状的数据键。
pub const TRAITS_KEY: &str = "farm.traits";

/// 种子要带的性状数据；野生性状不带数据，与合成、割草得到的种子能叠在一起。
pub fn seed_data(traits: Traits) -> Option<Vec<u8>> {
    (traits != WILD_TRAITS).then(|| vec![traits.growth, traits.fruit, traits.resist])
}

/// 读回种子数据里的性状；缺失或损坏按野生性状。
pub fn seed_traits(data: Option<&[u8]>) -> Traits {
    match data {
        Some(&[growth, fruit, resist]) if growth.max(fruit).max(resist) <= mw_crops::TRAIT_MAX => {
            Traits {
                growth,
                fruit,
                resist,
            }
        }
        _ => WILD_TRAITS,
    }
}

impl FarmHost {
    /// 在耕地上立一根空作物架。宿主已放好架子方块并扣了物品。
    pub fn place_stick(&mut self, pos: BlockPos, now: u64) {
        let arg = cell_arg(pos);
        if self.cell(pos).is_none() {
            self.till(pos, now);
        }
        let _ = self.run(now, format!("clear {arg}"));
        let _ = self.run(now, format!("cross {arg}"));
    }

    /// 撤掉该耕地上的空架记录。
    pub fn remove_stick(&mut self, pos: BlockPos, now: u64) {
        let _ = self.run(now, format!("unstick {}", cell_arg(pos)));
    }

    /// 带性状种下一株作物，其余同 [`Self::plant_crop`]。
    pub fn plant_traited(&mut self, pos: BlockPos, crop: &FieldCrop, traits: Traits, now: u64) {
        let _ = self.run(now, format!("clear {}", cell_arg(pos)));
        let _ = self.run(
            now,
            format!(
                "plant {} base:crop_{} {} {} {}",
                cell_arg(pos),
                crop.id,
                traits.growth,
                traits.fruit,
                traits.resist
            ),
        );
    }

    /// 该耕地上作物的性状。
    pub fn traits_at(&self, pos: BlockPos) -> Option<Traits> {
        self.farm.traits_at(pos_of(pos))
    }

    /// 耕地上方的方块 `above` 该换成什么，才能显示第 `stage` 阶段：
    /// 作物换阶段方块；空架上长出了后代时换成后代的作物方块。无须改动返回 `None`。
    pub fn shown_block(&self, farm_pos: BlockPos, above: &str, stage: u8) -> Option<&'static str> {
        let index = usize::from(stage.clamp(1, 4)) - 1;
        if above == CROP_STICK_BLOCK {
            return Some(self.crop_at(farm_pos)?.blocks[index]);
        }
        let (crop, current) = crop_of_block(above)?;
        (current != stage).then(|| crop.blocks[index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::crops::field_table;
    use crate::FarmModule;

    #[test]
    fn crossing_sprouts_a_traited_child_between_mature_parents() {
        let mut farm = FarmModule::system_with(7, field_table());
        // 胡萝卜要凉爽适中的气候。
        farm.run(0, "weather 1 1 on").unwrap();
        for x in [-1, 1] {
            farm.run(0, &format!("plant {x},0,0 base:crop_carrot 15 15 15"))
                .unwrap();
        }
        farm.run(0, "cross 0,0,0").unwrap();
        let middle = crate::Pos::new(0, 0, 0);
        let mut now = 0;
        while farm.crop_id_at(middle).is_none() && now < 3_600_000 {
            now += 30_000;
            farm.advance(now);
        }
        assert_eq!(farm.crop_id_at(middle).as_deref(), Some("base:crop_carrot"));
        let child = farm.traits_at(middle).unwrap();
        assert!(child.growth >= 14 && child.fruit >= 14 && child.resist >= 14);
        assert!(farm.run(now, "unstick 0,0,0").is_err());
    }

    #[test]
    fn seed_data_round_trips_and_ignores_junk() {
        assert_eq!(seed_data(WILD_TRAITS), None);
        let bred = Traits {
            growth: 9,
            fruit: 3,
            resist: 15,
        };
        assert_eq!(seed_traits(seed_data(bred).as_deref()), bred);
        assert_eq!(seed_traits(Some(&[16, 0, 0])), WILD_TRAITS);
        assert_eq!(seed_traits(Some(&[1])), WILD_TRAITS);
    }
}
