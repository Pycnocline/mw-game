//! 联机近战：沿视线挑出射程内最近的敌怪，交给宿主发 Attack 命令。
//!
//! 选目标的规则与单机一致（同一射程、冷却，且方块更近时不攻击）。本机不预测生命，
//! 伤害、击杀与掉落都以服务端回来的生物与掉落同步为准。

use super::RemoteCmd;
use crate::pack_dispatch::MELEE_COOLDOWN_MS;
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput as PlayerOutput};

/// 工作犬：可喂食，挨打只倒下。
const HOUND_KIND: &str = "base:fauna_work_hound";

/// 可近战的生物种类：战斗包敌怪与畜牧包牲畜。不依赖对应特性，没装的包注册表里查不到，也就不会命中。
const TARGET_KINDS: [&str; 6] = [
    "base:animal_dairy",
    "base:animal_fowl",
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
        let Some(id) = self.aimed_actor(out, |k| TARGET_KINDS.contains(&k) || k == HOUND_KIND)
        else {
            return;
        };
        let Some(edits) = self.remote_edits.as_mut() else {
            return;
        };
        edits.sync.attack = Some(id);
        self.predict_hurt_actor(id);
        self.attack_cooldown_ms = MELEE_COOLDOWN_MS;
    }

    /// 视线上最近、没被方块挡住且种类符合 `wanted` 的生物。
    fn aimed_actor(&self, out: &PlayerOutput, wanted: impl Fn(&str) -> bool) -> Option<u64> {
        let hit = self.hit_actor(
            out.camera.eye.to_array(),
            self.player.look.direction().to_array(),
            self.player.cfg.reach,
        )?;
        if out.target.is_some_and(|bt| bt.distance <= hit.distance) {
            return None;
        }
        let rec = self.remote_life.as_ref()?.records.get(&hit.id)?;
        let kind = self.dim.actors.kind_name(rec.kind)?;
        wanted(kind).then_some(hit.id)
    }

    /// 手里拿着东西对工作犬按使用键：排一条喂食命令。返回这次按键是否已有去处。
    pub(crate) fn pick_remote_feed(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        holding: bool,
    ) -> bool {
        if !input.use_pressed || !holding {
            return false;
        }
        let Some(actor_id) = self.aimed_actor(out, |k| k == HOUND_KIND) else {
            return false;
        };
        self.push_remote_use(RemoteCmd::FeedHound { actor_id });
        true
    }

    /// 取走本帧选中的攻击目标；没有则不发命令。
    pub fn remote_attack_cmd(&mut self) -> Option<RemoteCmd> {
        let id = self.remote_edits.as_mut()?.sync.attack.take()?;
        Some(RemoteCmd::Attack { actor_id: id })
    }
}

#[cfg(all(test, feature = "combat"))]
mod tests;
