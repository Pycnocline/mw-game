//! 遇敌：看得见的打掉，打不过就跑；死了记下遗物箱再重生。

use crate::bot::{Bot, DT};
use crate::diary::Doing;
use glam::Vec3;
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;

/// 打了十五秒还没分出胜负，多半够不着，先不理它这么久，秒。
const TRUCE: f64 = 45.0;

/// 一只敌对生物。
#[derive(Clone, Debug)]
pub struct Foe {
    /// 种类名。
    pub kind_name: String,
    /// 脚的位置。
    pub pos: [f32; 3],
    /// 身高。
    pub height: f32,
}

/// `within` 格内最近的敌对生物。
fn nearest_foe(game: &VoxelGame, from: Vec3, within: f32, seen_from: Option<Vec3>) -> Option<Foe> {
    let seen = |pos: [f32; 3], height: f32| {
        let Some(eye) = seen_from else { return true };
        let to = Vec3::from(pos) + Vec3::Y * height * 0.6 - eye;
        game.pick_far(eye, to.normalize_or_zero(), to.length())
            .is_none()
    };
    game.actor_instances(1.0)
        .into_iter()
        .filter(|a| a.kind_name.contains("mob_"))
        .map(|a| ((Vec3::from(a.pos) - from).length(), a))
        .filter(|(d, a)| *d < within && seen(a.pos, a.height))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, a)| Foe {
            kind_name: a.kind_name,
            pos: a.pos,
            height: a.height,
        })
}

impl Bot {
    /// 记下死因和遗物箱的位置。
    pub(crate) fn bury(&mut self, out: &FrameOutput) {
        if let Some(d) = &out.died {
            self.diary.note(format!("死因：{:?}", d.source));
            self.graves.extend(d.relic.map(|at| (at, 0)));
        }
    }

    /// 死了：等遗物箱放好，再重生。
    pub(crate) fn die(&mut self) {
        self.diary.all.deaths += 1;
        let at = self.cell();
        self.diary.note(format!("死在 {},{},{}", at.x, at.y, at.z));
        // 遗物箱在倒下后的下一帧才放好。
        for _ in 0..20 {
            let out = self.raw_frame(&FrameInput::default(), DT);
            self.bury(&out);
        }
        self.game.respawn();
        for _ in 0..20 {
            self.raw_frame(&FrameInput::default(), DT);
        }
        self.health = 0;
    }

    /// 离得最近的敌对生物。
    pub fn threat(&self, within: f32) -> Option<Foe> {
        nearest_foe(&self.game, self.feet(), within, None)
    }

    /// 看得见的敌对生物里最近的。
    pub(crate) fn foe_in_sight(&self, within: f32) -> Option<Foe> {
        nearest_foe(&self.game, self.feet(), within, Some(self.eye()))
    }

    /// 赤手空拳或者血不多了，打不过。
    fn weak(&self) -> bool {
        self.health < 8 || !self.armed()
    }

    /// 背着怪跑开。敌怪比人慢，跑直线就能甩掉。
    fn flee(&mut self) {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Fight);
        let deaths = self.diary.all.deaths;
        for i in 0..200 {
            let Some(a) = self.threat(14.0) else { break };
            if self.diary.all.deaths > deaths {
                break;
            }
            let away = (self.feet() - Vec3::from(a.pos))
                .with_y(0.0)
                .normalize_or(Vec3::X);
            // 前面有坎就跳，跑不动就偏个方向。
            let side = Vec3::new(-away.z, 0.0, away.x) * (i / 40 % 3 - 1) as f32 * 0.7;
            let look = self.eye() + (away + side) * 5.0;
            let mut input = FrameInput {
                mouse_delta: self.turn_to(look).0,
                ..FrameInput::default()
            };
            input.movement.forward = 1.0;
            input.movement.sprint = true;
            input.movement.jump = true;
            self.tick(input);
        }
        self.diary.doing = was;
    }

    /// 看得见的怪先打掉，最多打十五秒。
    pub(crate) fn fight(&mut self) {
        self.in_fight = true;
        if self.weak() {
            self.flee();
            self.in_fight = false;
            return;
        }
        let was = std::mem::replace(&mut self.diary.doing, Doing::Fight);
        let deaths = self.diary.all.deaths;
        self.take_best_weapon();
        let mut hidden = 0;
        for round in 0..300 {
            if round == 299 {
                self.truce = self.diary.all.total() + TRUCE;
            }
            let Some(a) = self.foe_in_sight(11.0) else {
                // 躲到拐角后面了，等两下看它出不出来。
                hidden += 1;
                if hidden > 10 {
                    break;
                }
                self.tick(FrameInput::default());
                continue;
            };
            if self.diary.all.deaths > deaths || self.weak() {
                break;
            }
            let mid = Vec3::from(a.pos) + Vec3::Y * a.height * 0.6;
            let (mouse_delta, _) = self.turn_to(mid);
            let far = (mid - self.eye()).length();
            let mut input = FrameInput {
                mouse_delta,
                attack_held: far < 4.0,
                ..FrameInput::default()
            };
            input.movement.forward = if far > 2.5 { 1.0 } else { -0.3 };
            input.movement.jump = far > 2.5;
            self.tick(input);
        }
        self.diary.doing = was;
        self.in_fight = false;
    }
}
