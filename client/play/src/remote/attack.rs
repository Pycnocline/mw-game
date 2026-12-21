//! 联机近战：沿视线挑出射程内最近的敌怪，交给宿主发 Attack 命令。
//!
//! 选目标的规则与单机一致（同一射程、冷却，且方块更近时不攻击）。本机不预测生命，
//! 伤害、击杀与掉落都以服务端回来的生物与掉落同步为准。

use super::RemoteCmd;
use crate::pack_dispatch::MELEE_COOLDOWN_MS;
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput as PlayerOutput};

/// 战斗包敌怪的稳定种类名。不依赖 `combat` 特性，没装战斗包时注册表里查不到它，也就不会命中。
const MOB_KINDS: [&str; 4] = [
    "base:mob_wanderer",
    "base:mob_wanderer_ranged",
    "base:mob_shocker",
    "base:mob_blinker",
];

impl VoxelGame {
    /// 每个远端帧调用：冷却走完且按住攻击时，记下视线上最近的敌怪。
    pub(crate) fn pick_remote_attack(&mut self, input: &FrameInput, out: &PlayerOutput, dt: f32) {
        let dt_ms = (dt.max(0.) * 1000.) as u64;
        self.attack_cooldown_ms = self.attack_cooldown_ms.saturating_sub(dt_ms);
        if !input.attack_held || self.attack_cooldown_ms > 0 {
            return;
        }
        let Some(hit) = self.hit_actor(
            out.camera.eye.to_array(),
            self.player.look.direction().to_array(),
            self.player.cfg.reach,
        ) else {
            return;
        };
        if out.target.is_some_and(|bt| bt.distance <= hit.distance) {
            return;
        }
        let is_mob = self.remote_life.as_ref().is_some_and(|life| {
            life.records.get(&hit.id).is_some_and(|rec| {
                self.dim
                    .actors
                    .kind_name(rec.kind)
                    .is_some_and(|k| MOB_KINDS.contains(&k))
            })
        });
        let Some(edits) = self.remote_edits.as_mut().filter(|_| is_mob) else {
            return;
        };
        edits.sync.attack = Some(hit.id);
        self.attack_cooldown_ms = MELEE_COOLDOWN_MS;
    }

    /// 取走本帧选中的攻击目标；没有则不发命令。
    pub fn remote_attack_cmd(&mut self) -> Option<RemoteCmd> {
        let id = self.remote_edits.as_mut()?.sync.attack.take()?;
        Some(RemoteCmd::Attack { actor_id: id })
    }
}

#[cfg(all(test, feature = "combat"))]
mod tests;
