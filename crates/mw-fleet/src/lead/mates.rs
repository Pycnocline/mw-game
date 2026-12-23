//! 旁边别的载具也放进本机的物理，撞得上，也能停在上面。
use super::ghost::{Gap, Ghost};
use super::{Fix, Lead, Scene};
use crate::fleet::{Berth, State, RATE};
use crate::slip::length;
use mw_motion::Pose;
use mw_world::BlockAccess;

/// 这么近的才放进来，格。
const NEAR: f64 = 12.0;
/// 最多放几辆。
const MATES: usize = 6;

impl Lead {
    /// 近处的放进来，走远的拿掉，方块改过的跟着改。
    pub(super) fn meet<W: BlockAccess + ?Sized>(&mut self, scene: &Scene<'_, W>, fixes: &[Fix]) {
        let Some(at) = self.own.as_ref().and_then(|g| g.pose(&self.physics)) else {
            return;
        };
        let berth = |key| scene.fleet.berths.get(&key);
        let mine = berth(self.key).map_or(0.0, size);
        let near = |f: &&Fix| {
            let away = length(std::array::from_fn(|i| f.pose.at[i] - at.at[i]));
            f.key != self.key && away < mine + berth(f.key).map_or(0.0, size) + NEAR
        };
        let near: Vec<&Fix> = fixes.iter().filter(near).take(MATES).collect();
        let last = self.last();
        let physics = &mut self.physics;
        self.mates.retain(|key, g| {
            let fix = near.iter().find(|f| f.key == *key);
            let keep = fix.zip(scene.spaces.get(*key)).is_some_and(|(f, space)| {
                g.revision == f.revision || g.refit(physics, scene.catalog, space, f.revision)
            });
            if !keep {
                physics.remove(g.id);
            }
            keep
        });
        for fix in near {
            let (Some(b), Some(space)) = (berth(fix.key), scene.spaces.get(fix.key)) else {
                continue;
            };
            if !self.mates.contains_key(&fix.key) {
                let as_is = (b.heading, fix.revision);
                let made = Ghost::build(physics, scene.catalog, space, as_is, &fix.at(last));
                self.mates.extend(made.map(|g| (fix.key, g)));
            }
            if let (Some(g), State::Mirrored(_, spin)) = (self.mates.get(&fix.key), &b.state) {
                let c = Some(spin.controls).filter(|c| c.manned);
                physics.control(g.id, c.unwrap_or_default());
            }
        }
    }

    /// 旁边的和服务端差得最多的那辆差多少。没记着那一步的不算。
    pub(super) fn mates_off(&self, fixes: &[Fix]) -> Gap {
        let each = fixes
            .iter()
            .filter_map(|f| self.mates.get(&f.key)?.gap(f.step, &f.pose));
        each.max().unwrap_or(Gap::Close)
    }

    pub(super) fn rewind_mates(&mut self, fixes: &[Fix], step: u64) {
        for f in fixes {
            if let Some(g) = self.mates.get_mut(&f.key) {
                let controls = self.physics.memory(g.id).map(|m| m.controls);
                g.rewind(&mut self.physics, step, &f.at(step));
                self.physics.control(g.id, controls.unwrap_or_default());
            }
        }
    }
}

impl Fix {
    /// 照当时的速度推到第 `step` 步，最多推一秒。
    fn at(&self, step: u64) -> Pose {
        let steps = (step as f64 - self.step as f64).clamp(-60.0, 60.0);
        let dt = steps / RATE as f64;
        Pose {
            at: std::array::from_fn(|i| self.pose.at[i] + self.pose.velocity[i] * dt),
            ..self.pose
        }
    }
}

/// 从空间原点到最远一角大约多远。
fn size(b: &Berth) -> f64 {
    let (lo, hi) = b.bounds;
    let far = |i: usize| f64::from(lo[i].abs().max(hi[i].abs() + 1));
    length([far(0), far(1), far(2)])
}
