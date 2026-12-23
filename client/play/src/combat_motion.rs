//! 挨打与出手的画面反馈：闪红、被打死时倒下、出手时前扑。只管画面，按墙钟走，单机联机同一套。

use crate::game::VoxelGame;
use mw_scene::voxel::actor_tip::Tip;
use mw_scene::voxel::actors::ActorRenderInstance;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI};
use std::time::{Duration, Instant};

const FLASH: Duration = Duration::from_millis(200);
/// 被打死的生物倒下后还留多久。
const FALL: Duration = Duration::from_millis(700);
/// 倒到底用多久。
const TOPPLE: Duration = Duration::from_millis(400);
const STRIKE: Duration = Duration::from_millis(350);
/// 出手时最多前倾多少，弧度。
const LUNGE: f32 = 0.45;
/// 联机时多近的敌怪算打到了自己，格。
const REACH: f32 = 3.0;

#[derive(Default)]
pub(crate) struct Motions {
    /// 最近挨打的：什么时候，挨打前画在哪。
    struck: BTreeMap<u64, (Instant, Option<ActorRenderInstance>)>,
    strikes: BTreeMap<u64, Instant>,
}

impl Motions {
    /// 生物 `id` 出手打了人。
    pub(crate) fn strike(&mut self, id: u64) {
        let now = Instant::now();
        self.strikes.retain(|_, at| now - *at < STRIKE);
        self.strikes.insert(id, now);
    }
}

impl VoxelGame {
    /// 联机只知道自己掉了血：让身边最近的敌怪做出手的动作。
    pub(crate) fn nearest_mob_strikes(&mut self) {
        let me = self.player.body.pos.to_array();
        let gap = |a: &ActorRenderInstance| (a.pos[0] - me[0]).hypot(a.pos[2] - me[2]);
        let nearest = self
            .actor_instances(1.0)
            .into_iter()
            .filter(|a| a.kind_name.starts_with("base:mob_") && gap(a) < REACH)
            .min_by(|a, b| gap(a).total_cmp(&gap(b)));
        if let Some(mob) = nearest {
            self.dim.actors.motions.strike(mob.id);
        }
    }

    /// 生物 `id` 此刻画在哪；要在可能移除它的动作之前取。
    pub(crate) fn seen_actor(&self, id: u64) -> Option<ActorRenderInstance> {
        self.actor_instances(1.0).into_iter().find(|a| a.id == id)
    }

    /// 生物 `id` 挨了打；`seen` 是挨打前的样子，打死了照它画倒下。
    pub(crate) fn hit_feedback(&mut self, id: u64, seen: Option<ActorRenderInstance>) {
        let now = Instant::now();
        let struck = &mut self.dim.actors.motions.struck;
        struck.retain(|_, (at, _)| now - *at < FALL);
        struck.insert(id, (now, seen));
    }

    pub(crate) fn actor_is_flashing(&self, id: u64) -> bool {
        let struck = self.dim.actors.motions.struck.get(&id);
        struck.is_some_and(|(at, _)| at.elapsed() < FLASH)
    }

    /// 出手前扑的幅度。
    pub(crate) fn strike_tip(&self, id: u64) -> Tip {
        let t = self
            .dim
            .actors
            .motions
            .strikes
            .get(&id)
            .map(Instant::elapsed);
        let lean = t.filter(|t| *t < STRIKE).map_or(0.0, |t| {
            (t.as_secs_f32() / STRIKE.as_secs_f32() * PI).sin() * LUNGE
        });
        Tip { lean, roll: 0.0 }
    }

    /// 刚被打死、还在往下倒的生物。
    pub(crate) fn falling_actors(&self) -> Vec<(ActorRenderInstance, Tip)> {
        let struck = &self.dim.actors.motions.struck;
        struck
            .iter()
            .filter(|(id, (at, _))| at.elapsed() < FALL && self.actor_record(**id).is_none())
            .filter_map(|(_, (at, seen))| {
                let part = (at.elapsed().as_secs_f32() / TOPPLE.as_secs_f32()).min(1.0);
                let roll = part * part * FRAC_PI_2;
                Some((seen.clone()?, Tip { lean: 0.0, roll }))
            })
            .collect()
    }
}
