//! 护甲属性与纯整数减伤、磨损、击退抗性规则。
//!
//! 规则只使用整数与定点数运算（千分比、`u128` 中间值），
//! 确保单机与独立服务端在相同输入下得到完全一致的结果。

use serde::Deserialize;

use crate::item::{ItemRegistry, ItemStack};

/// 附加数据中存放护甲已损耗耐久的键（小端 4 字节 `u32`）。
pub const ARMOR_WEAR_KEY: &str = "armor.wear";

/// 护甲槽位类别，声明顺序即槽号顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArmorSlot {
    /// 头盔。
    Head,
    /// 胸甲。
    Chest,
    /// 护腿。
    Legs,
    /// 靴子。
    Boots,
}

/// 护甲槽位的固定顺序，下标即槽号。
pub const ARMOR_KINDS: [ArmorSlot; 4] = [
    ArmorSlot::Head,
    ArmorSlot::Chest,
    ArmorSlot::Legs,
    ArmorSlot::Boots,
];

/// 护甲槽位数量。
pub const ARMOR_SLOTS: usize = ARMOR_KINDS.len();

/// 单件物品的护甲规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct ArmorSpec {
    /// 穿戴部位。
    pub slot: ArmorSlot,
    /// 护甲值。
    pub defense: u32,
    /// 护甲韧性。
    #[serde(default)]
    pub toughness: u32,
    /// 击退抗性（千分比，`0..=1000`）。
    #[serde(default)]
    pub knockback_resistance_permille: u16,
    /// 最大耐久度（须大于 0）。
    pub max_durability: u32,
}

/// 穿戴中护甲汇总后的防御属性。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmorStats {
    /// 总护甲值。
    pub defense: u32,
    /// 总护甲韧性。
    pub toughness: u32,
    /// 总击退抗性（千分比，已夹紧至 `0..=1000`）。
    pub knockback_resistance_permille: u16,
}

impl ArmorStats {
    /// 累加一件护甲的属性。
    pub fn add(&mut self, spec: ArmorSpec) {
        self.defense = self.defense.saturating_add(spec.defense);
        self.toughness = self.toughness.saturating_add(spec.toughness);
        self.knockback_resistance_permille = self
            .knockback_resistance_permille
            .saturating_add(spec.knockback_resistance_permille)
            .min(1_000);
    }

    /// 计算受护甲减伤后的整数伤害值。
    ///
    /// - `d_m = defense * 1000`、`min_d_m = d_m / 5`
    /// - `pierce_m = (4 * raw_damage * 1000) / (toughness + 8)`
    /// - `eff_m = clamp(max(d_m - pierce_m, min_d_m), 0, 20_000)`（最高 80% 减伤）
    /// - `taken = ((raw_damage * (25_000 - eff_m)) + 12_500) / 25_000`
    /// - 当 `raw_damage > 0` 时，结果夹紧至 `1..=raw_damage`。
    pub fn reduce_damage(&self, raw_damage: u32) -> u32 {
        if raw_damage == 0 {
            return 0;
        }
        if self.defense == 0 {
            return raw_damage;
        }
        let raw = u128::from(raw_damage);
        let d_m = u128::from(self.defense) * 1_000;
        let min_d_m = d_m / 5;
        let pierce_m = (4 * raw * 1_000) / (u128::from(self.toughness) + 8);
        let eff_m = d_m.saturating_sub(pierce_m).max(min_d_m).min(20_000);
        let taken = (raw * (25_000 - eff_m) + 12_500) / 25_000;
        taken.clamp(1, raw) as u32
    }

    /// 每次实际生效的护甲减伤命中时，每件在身护甲应扣除的耐久点数。
    pub fn durability_wear(raw_damage: u32) -> u32 {
        if raw_damage == 0 {
            0
        } else {
            (raw_damage / 4).max(1)
        }
    }

    /// 按击退抗性缩放整数击退速度（毫米每秒）。
    pub fn reduce_knockback_mm_s(&self, vel: [i32; 3]) -> [i32; 3] {
        let keep = 1_000i64 - i64::from(self.knockback_resistance_permille.min(1_000));
        if keep == 0 {
            return [0, 0, 0];
        }
        vel.map(|v| (i64::from(v) * keep / 1_000) as i32)
    }

    /// 按击退抗性缩放浮点击退速度（米每秒）。
    pub fn reduce_knockback_f32(&self, vel: [f32; 3]) -> [f32; 3] {
        let res = self.knockback_resistance_permille.min(1_000);
        if res == 1_000 {
            return [0.0; 3];
        }
        let keep = f32::from(1_000 - res) / 1_000.0;
        vel.map(|v| v * keep)
    }
}

impl ItemRegistry {
    /// 读取护甲堆叠当前已损耗的耐久值，未损耗或数据异常时返回 `0`。
    pub fn armor_wear(&self, stack: ItemStack) -> u32 {
        self.entry(stack, ARMOR_WEAR_KEY)
            .and_then(|bytes| <[u8; 4]>::try_from(bytes.as_slice()).ok())
            .map(u32::from_le_bytes)
            .unwrap_or(0)
    }

    /// 返回护甲的 `(剩余耐久, 最大耐久)`；非护甲返回 `None`。
    pub fn armor_durability(&self, stack: ItemStack) -> Option<(u32, u32)> {
        let spec = self.get(stack.item).armor?;
        Some((
            spec.max_durability.saturating_sub(self.armor_wear(stack)),
            spec.max_durability,
        ))
    }

    /// 对护甲扣除 `amount` 点耐久：非护甲原样返回，耗尽时返回 `None`。
    pub fn damage_armor(&self, stack: ItemStack, amount: u32) -> Option<ItemStack> {
        let Some(spec) = self.get(stack.item).armor else {
            return Some(stack);
        };
        let new_wear = self.armor_wear(stack).saturating_add(amount);
        if new_wear >= spec.max_durability {
            return None;
        }
        Some(self.with_entry(
            stack,
            ARMOR_WEAR_KEY,
            (new_wear > 0).then(|| new_wear.to_le_bytes().to_vec()),
        ))
    }
}
