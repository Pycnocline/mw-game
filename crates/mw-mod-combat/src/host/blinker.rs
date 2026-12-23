//! 瞬移幼体：中立，不追玩家也不伤人。贴近的震荡者被推开几格；受袭后水平瞬移躲开。
//! 位移由 `mw_combat::tools_hostile_fauna_later` 的 `blinker_hit`、`blink_destination` 按世界种子与游戏毫秒算出；
//! 落点必须有立足处，否则原地不动，也从不破坏方块。
use mw_runtime::Coord;

use super::ai::AiOutput;
use super::data::{
    BLINKER_PUSH_CELLS, BLINK_MAX_CELLS, MOB_ATTACK_COOLDOWN_MS, MOB_ATTACK_RADIUS_MM,
    MOB_SHOCKER_KIND,
};
use super::driver::CombatHost;
use super::ground::{standable_feet, Ground};
use mw_combat::tools_hostile_fauna_later::{
    blink_destination, blinker_attacks, blinker_hit, TargetClass,
};
use mw_runtime::ActorPose;

fn cell_of(pose: &ActorPose) -> [Coord; 3] {
    pose.pos_mm.map(|v| v.div_euclid(1_000))
}

fn centered(feet: [Coord; 3], old: ActorPose) -> ActorPose {
    let [x, y, z] = feet;
    ActorPose {
        pos_mm: [x * 1_000 + 500, y * 1_000, z * 1_000 + 500],
        vel_mm_s: [0; 3],
        ..old
    }
}

impl CombatHost {
    /// 瞬移幼体 `id` 本轮的行动：先处理受袭瞬移，再推开触及圈内最近的震荡者（冷却同近战）。
    /// `live` 是此刻在世敌怪的最新位姿。落点没有立足处则不动。
    pub(super) fn blinker_turn(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: &ActorPose,
        live: &[(u64, ActorPose)],
        g: &dyn Ground,
        out: &mut AiOutput,
    ) {
        let mut me = *pose;
        if let Some(struck_ms) = self.blink_due.remove(&id) {
            let to = blink_destination(cell_of(&me), BLINK_MAX_CELLS, self.seed(), struck_ms);
            if let Some(feet) = standable_feet(g, to[0], to[2], to[1] + 1, 3) {
                me = centered(feet, me);
                let [x, y, z] = feet;
                self.send(now_ms, &format!("move {id} {x} {y} {z}"));
                out.poses.push((id, me));
            }
        }
        let last = self.view().enemies.get(&id).map_or(0, |m| m.last_attack_ms);
        if !blinker_attacks(TargetClass::Explosive)
            || now_ms < last.saturating_add(MOB_ATTACK_COOLDOWN_MS)
        {
            return;
        }
        let nearest = live
            .iter()
            .filter(|(o, _)| {
                self.view()
                    .enemies
                    .get(o)
                    .is_some_and(|m| m.kind == MOB_SHOCKER_KIND)
            })
            .map(|&(o, p)| {
                let dx = i64::from(p.pos_mm[0]) - i64::from(me.pos_mm[0]);
                let dz = i64::from(p.pos_mm[2]) - i64::from(me.pos_mm[2]);
                (
                    dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz)),
                    o,
                    p,
                )
            })
            .filter(|&(d, ..)| d <= MOB_ATTACK_RADIUS_MM * MOB_ATTACK_RADIUS_MM)
            .min_by_key(|&(d, o, _)| (d, o));
        let Some((_, target, tp)) = nearest else {
            return;
        };
        self.send(now_ms, &format!("attacked {id} {now_ms}"));
        let hit = blinker_hit(cell_of(&me), cell_of(&tp), BLINKER_PUSH_CELLS);
        let to = hit.pushed_to;
        if let Some(feet) = standable_feet(g, to[0], to[2], to[1] + 1, 3) {
            let [x, y, z] = feet;
            self.send(now_ms, &format!("move {target} {x} {y} {z}"));
            out.poses.push((target, centered(feet, tp)));
        }
    }
}
