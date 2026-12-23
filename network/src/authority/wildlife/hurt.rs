//! 生物受伤序号表（`hurt_seq: u16`）：任何来源的伤害都递增，按玩家授权区块编码下发。

use super::{wire, AuthorityGrants, Wildlife};
use anyhow::{anyhow, Result};
use mw_mod_actors::ActorsRead;
use mw_session::PlayerId;
use mw_wire::ActorHurtEntry;

impl Wildlife {
    /// 记录生物 `id` 受到一次伤害，返回递增后的 `hurt_seq`（回绕安全，首次为 `1`）。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn mark_hurt(&mut self, id: u64) -> u16 {
        let entry = self.hurt_seqs.entry(id).or_insert(0);
        *entry = entry.wrapping_add(1);
        *entry
    }

    /// 按 `player` 的已授权且已加载区块编码可见生物的 `hurt_seq` 列表。
    pub(super) fn encode_hurt_seqs(
        &self,
        player: PlayerId,
        grants: &AuthorityGrants,
    ) -> Result<Vec<u8>> {
        let mut entries = Vec::new();
        for (&id, &hurt_seq) in &self.hurt_seqs {
            if hurt_seq == 0 {
                continue;
            }
            let Some(rec) = self.actors.book().get(id) else {
                continue;
            };
            let pos = wire::chunk(rec.pose.pos_mm);
            if self.loaded.contains(&pos) && grants.subscription(player, pos).is_some() {
                entries.push(ActorHurtEntry { id, hurt_seq });
            }
        }
        mw_wire::encode_actor_hurts(&entries).map_err(|e| anyhow!("actor hurt frame {e:?}"))
    }

    #[cfg(test)]
    pub(in crate::authority) fn encode_hurt_seqs_for_test(&self, id: u64) -> u16 {
        self.hurt_seqs.get(&id).copied().unwrap_or(0)
    }
}
