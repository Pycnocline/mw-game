//! 冲击波对在线玩家与敌怪的伤害，规则与单机相同。

use super::Group;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::Wildlife;
use anyhow::Result;
use mw_mod_actors::ActorsRead;
use mw_mod_blast::Pos;
use mw_mod_vitals::DamageSource;

impl Group {
    fn hit_player(&mut self, id: u64, at: Pos) -> u32 {
        let seen = self.players.entry(id).or_default();
        self.state.expose(seen, at).map_or(0, |h| h.damage)
    }

    fn hit_actor(&mut self, id: u64, at: Pos) -> u32 {
        let seen = self.actors.entry(id).or_default();
        self.state.expose(seen, at).map_or(0, |h| h.damage)
    }
}

impl AuthorityState {
    /// 推进之后按玩家和敌怪所在格子的波强度结算一次伤害。
    pub(super) fn settle_blast(&mut self) -> Result<()> {
        let mut hurt = Vec::new();
        for (player, feet) in self.online_positions() {
            if self.dims.current(player).dim != self.cur_dim {
                continue;
            }
            let body = [feet[0], feet[1] + 0.9, feet[2]].map(|v| v.floor() as i32);
            let groups = self.wildlife.blast.groups.values_mut();
            let hit: u32 = groups.map(|g| g.hit_player(player.0, body)).sum();
            if hit > 0 && self.vitals.rec(player.0).is_some_and(|r| !r.is_dead()) {
                hurt.push((player, hit));
            }
        }
        for (player, damage) in hurt {
            if let Err(e) = self.hurt(player, damage, DamageSource::Explosion) {
                // 例如死亡处的区块未加载：这一下办不成，不拖垮整个模拟刻。
                eprintln!("mw-network: 玩家 {} 的爆炸伤害没有结算：{e:#}", player.0);
            }
        }
        let Wildlife { actors, blast, .. } = &mut self.wildlife;
        let mut struck = Vec::new();
        for rec in actors.book().active() {
            let at = rec.pose.pos_mm.map(|v| v.div_euclid(1000));
            let groups = blast.groups.values_mut();
            let hit: u32 = groups.map(|g| g.hit_actor(rec.id, at)).sum();
            if hit > 0 {
                struck.push((rec.id, hit));
            }
        }
        blast.groups.retain(|_, group| {
            group.state.close_round();
            !group.state.is_idle()
        });
        self.blast_mobs(&struck)
    }
}
