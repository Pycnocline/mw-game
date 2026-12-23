//! 推进之后的结算：冲击波对玩家和生物的伤害与推力。

use crate::pack_ctx::PackEvent;
use crate::VoxelGame;
use glam::Vec3;
use mw_mod_actors::ActorsRead;
use mw_mod_blast::Hit;
use mw_vitals::DamageSource;

/// 被推开的速度，单位米每秒；总带一点向上，贴地也推得动。
fn shove(hit: Hit) -> Vec3 {
    let dir = Vec3::from_array(hit.push.map(|v| v as f32)).normalize_or_zero();
    let speed = (f32::from(hit.force) / 6.0).min(18.0);
    (dir + Vec3::Y * 0.35).normalize_or_zero() * speed
}

impl VoxelGame {
    /// 推进之后结算：先是玩法包排入的伤害，再是冲击波对玩家和生物的伤害与推力。
    pub(crate) fn settle_damage(&mut self, pending: Vec<(DamageSource, u32)>) {
        for (source, amount) in pending {
            self.apply_damage(source, amount);
        }
        let blast = &mut self.dim.physics.blast;
        let body = self.player.body.pos + glam::DVec3::Y * 0.9;
        let cell = body.floor().as_ivec3().to_array();
        let hit = blast.state.expose(&mut blast.player, cell);
        blast.struck.clear();
        for rec in self.dim.actors.domain.book().active() {
            let at = rec.pose.pos_mm.map(|v| v.div_euclid(1000));
            let seen = blast.actors.entry(rec.id).or_default();
            if let Some(hit) = blast
                .state
                .expose(seen, at)
                .filter(|h| h.damage > 0 || h.force > 0)
            {
                blast.struck.push(PackEvent::Blasted {
                    actor_id: rec.id,
                    damage: hit.damage,
                    push: hit.push,
                    force: hit.force,
                });
            }
        }
        blast.state.close_round();
        if blast.state.is_idle() {
            blast.actors.clear();
        }
        if let Some(hit) = hit {
            let push = shove(hit).to_array();
            self.player.body.vel += Vec3::from_array(self.life.armor.reduce_knockback_f32(push));
            if hit.damage > 0 {
                self.apply_damage(DamageSource::Explosion, hit.damage);
            }
        }
    }
}
