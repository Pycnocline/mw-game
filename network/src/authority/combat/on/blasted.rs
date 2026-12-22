//! 敌怪挨炸：与单机同一条伤害规则，倒下的从生物台账移除并把战利品留在原地。

use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_mod_combat::host::{Strike, BONE_ITEM, MOB_KINDS, SHOCK_POWDER_ITEM};
use mw_runtime::action::ResKey;

impl AuthorityState {
    /// `struck` 是这一步挨到冲击波的生物与伤害点数；不是敌怪的不受伤。
    pub(in crate::authority) fn blast_mobs(&mut self, struck: &[(u64, u32)]) -> Result<()> {
        let now = self.world.now_ms();
        for &(id, damage) in struck {
            let Some(rec) = self.wildlife.actor_record(id) else {
                continue;
            };
            let hostile = MOB_KINDS.iter().any(|k| self.wildlife.is_kind(id, k));
            let Some(combat) = self.combat.as_mut().filter(|_| hostile) else {
                continue;
            };
            let strike = combat.host.hurt(now, id, &rec.pose, damage);
            let Strike::Killed { loot, powder, .. } = strike else {
                continue;
            };
            self.wildlife.despawn(id);
            let at = rec.pose.pos_mm.map(|v| v.div_euclid(1000));
            for (key, count) in [(BONE_ITEM, loot), (SHOCK_POWDER_ITEM, powder)] {
                let item = table_index(self, &ResKey::plain(key.to_owned()));
                if let Some(item) = item.filter(|_| count > 0) {
                    self.land_spoil(at, item, count)?;
                }
            }
        }
        Ok(())
    }
}
