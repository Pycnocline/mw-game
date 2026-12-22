//! 穿戴中的饰品对玩法的影响。数值规则在 `mw-gear`，这里只把结果交给玩家移动和生命。

use crate::{Survival, VoxelGame};

impl VoxelGame {
    /// 按当前饰品设置移动倍率，每帧在玩家移动之前调用。
    pub(crate) fn wear_effects(&mut self, survival: Option<&Survival<'_>>) {
        self.player.cfg.gear_scale =
            survival.map_or(1.0, |s| s.inv.loadout(s.items).speed(1000) as f32 / 1000.0);
        #[cfg(feature = "factory")]
        if survival.is_some_and(|s| s.inv.loadout(s.items).shielded()) {
            self.life.shield.get_or_insert_with(Default::default);
        } else {
            self.life.shield = None;
        }
        #[cfg(feature = "factory")]
        if survival.is_some_and(|s| s.inv.loadout(s.items).nourished()) {
            self.life.nourish.get_or_insert_with(Default::default);
        } else {
            self.life.nourish = None;
        }
        let bonus = survival.map_or(0, |s| s.inv.loadout(s.items).reach_bonus());
        self.player.cfg.reach = mw_player::PlayerConfig::default().reach + bonus as f32;
    }
}

/// 穿戴减免后的坠落伤害。
pub(crate) fn fall_reduced(survival: Option<&Survival<'_>>, damage: u32) -> u32 {
    survival.map_or(damage, |s| s.inv.loadout(s.items).fall_damage(damage))
}
