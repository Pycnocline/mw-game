//! 敌怪挨炸：与单机同一条伤害与击退规则，倒下的从生物台账移除并把战利品留在原地。

use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_mod_combat::host::{Strike, BONE_ITEM, MOB_KINDS, SHOCK_POWDER_ITEM};
use mw_runtime::action::ResKey;

impl AuthorityState {
    /// `struck` 是这一步挨到冲击波的生物、伤害点数、推开方向与强度；不是敌怪的不受影响。
    pub(in crate::authority) fn blast_mobs(
        &mut self,
        struck: &[(u64, u32, [i32; 3], u16)],
    ) -> Result<()> {
        let now = self.world.now_ms();
        for &(id, damage, push, force) in struck {
            let Some(rec) = self.wildlife.actor_record(id) else {
                continue;
            };
            let hostile = MOB_KINDS.iter().any(|k| self.wildlife.is_kind(id, k));
            if !hostile {
                continue;
            }
            let (killed, pushed) = {
                let Some(combat) = self.combat.as_mut() else {
                    continue;
                };
                let killed = if damage > 0 {
                    match combat.host.hurt(now, id, &rec.pose, damage) {
                        Strike::Killed { loot, powder, .. } => Some((loot, powder)),
                        _ => None,
                    }
                } else {
                    None
                };
                let pushed = if killed.is_none() && force > 0 {
                    combat
                        .host
                        .apply_blast_impulse(now, id, &rec.pose, push, force)
                } else {
                    None
                };
                (killed, pushed)
            };
            if let Some((loot, powder)) = killed {
                self.wildlife.despawn(id);
                let at = rec.pose.pos_mm.map(|v| v.div_euclid(1000));
                for (key, count) in [(BONE_ITEM, loot), (SHOCK_POWDER_ITEM, powder)] {
                    let item = table_index(self, &ResKey::plain(key.to_owned()));
                    if let Some(item) = item.filter(|_| count > 0) {
                        self.land_spoil(at, item, count)?;
                    }
                }
            } else {
                if damage > 0 {
                    self.wildlife.mark_hurt(id);
                }
                if let Some(pose) = pushed {
                    self.wildlife.set_pose(id, pose);
                }
            }
        }
        Ok(())
    }
}
