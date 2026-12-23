//! 工作犬：可驯服、不攻击、不死亡。连续喂三次油脂驯服；驯服后离主人远了就跟上去，
//! 八格内有敌对生物时吠叫并给出方位，被打只会倒下一分钟。位移与计时只看游戏毫秒，与调用频率无关。
//! 没有进度系统给阶段时（[`CombatHost::set_stage`] 默认 0）不刷出新的工作犬。
use mw_runtime::coord;
use mw_runtime::Coord;

use super::data::{HOUND_BARK_GAP_MS, HOUND_FOLLOW_CELLS, HOUND_STEP_MS, MOB_BLINKER_KIND};
use super::driver::CombatHost;
use super::ground::{standable_feet, Ground};
use mw_combat::tools_hostile_fauna_later::{hound_bark, hound_follow_step, Bark};
use mw_runtime::ActorPose;

/// 一次推进里一只工作犬的吠叫。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoundBark {
    /// 吠叫的工作犬编号。
    pub hound: u64,
    /// 最近敌对生物的位置与界面提示方向。
    pub bark: Bark,
}

/// 一次推进的结果，宿主依次落实。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HoundOutput {
    /// 跟随主人后的新位姿。
    pub poses: Vec<(u64, ActorPose)>,
    /// 本次推进新发出的吠叫。
    pub barks: Vec<HoundBark>,
}

/// 喂食的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feed {
    /// 台账里没有这只工作犬，什么都没发生。
    Void,
    /// 喂对了，还没驯服；给出已连续喂对的次数。
    Progress(u8),
    /// 喂错物品，进度清零。
    Reset,
    /// 已驯服（本次喂完或原本就是）。
    Tamed,
}

/// 单步方向对应的朝向（千分之一度），北为 z 减小方向。
fn yaw_of(dx: i32, dz: i32) -> i32 {
    match (dx, dz) {
        (0, 1) => 0,
        (1, 1) => 45_000,
        (1, 0) => 90_000,
        (1, -1) => 135_000,
        (0, -1) => 180_000,
        (-1, -1) => 225_000,
        (-1, 0) => 270_000,
        _ => 315_000,
    }
}

fn cell_of(pose: &ActorPose) -> [Coord; 3] {
    pose.pos_mm.map(|v| v.div_euclid(1_000))
}

impl CombatHost {
    /// 设置世界进度阶段；到了 [`mw_combat::tools_hostile_fauna_later::HOUND_MIN_STAGE`] 才会刷出工作犬。
    pub fn set_stage(&mut self, stage: u8) {
        self.stage = stage;
    }

    /// 玩家手持 `held`（物品键名）对工作犬 `id` 喂食；放进嘴里的只有油脂，宿主据 [`Feed::Progress`] 与
    /// [`Feed::Tamed`] 扣一个，[`Feed::Reset`] 不扣。
    pub fn feed_hound(&mut self, now_ms: u64, id: u64, held: &str) -> Feed {
        let Some(before) = self.view().later.hounds.get(&id).map(|h| h.tamed()) else {
            return Feed::Void;
        };
        let item = format!("base:{held}");
        let tamed = self.send_n(now_ms, &format!("hound_feed {id} {item}")) == Some(1);
        let feeds = self.view().later.hounds.get(&id).map_or(0, |h| h.feeds());
        if tamed {
            Feed::Tamed
        } else if feeds == 0 && !before {
            Feed::Reset
        } else {
            Feed::Progress(feeds)
        }
    }

    /// 工作犬受到伤害：不死亡，倒下一分钟。台账里没有则返回 `false`。
    pub fn hurt_hound(&mut self, now_ms: u64, id: u64) -> bool {
        if !self.view().later.hounds.contains_key(&id) {
            return false;
        }
        self.send(now_ms, &format!("hound_hurt {id} {now_ms}"));
        true
    }

    /// 推进工作犬：已驯服且未倒下的跟随 `owner`（脚下整格），并在八格内有敌对生物时吠叫。
    /// `hounds` 是此刻在世的工作犬与位姿；没有记录的先按未驯服登记。
    pub fn step_hounds(
        &mut self,
        now_ms: u64,
        dt_ms: u64,
        hounds: &[(u64, ActorPose)],
        owner: [Coord; 3],
        g: &dyn Ground,
    ) -> HoundOutput {
        let mut out = HoundOutput::default();
        let hostiles: Vec<[Coord; 3]> = self
            .view()
            .enemies
            .values()
            .filter(|e| e.kind != MOB_BLINKER_KIND)
            .map(|e| e.pos)
            .collect();
        let steps = (now_ms / HOUND_STEP_MS)
            .saturating_sub(now_ms.saturating_sub(dt_ms) / HOUND_STEP_MS)
            .min(4);
        for &(id, pose) in hounds {
            if !self.view().later.hounds.contains_key(&id) {
                self.send(now_ms, &format!("hound_add {id}"));
            }
            let Some(hound) = self.view().later.hounds.get(&id).cloned() else {
                continue;
            };
            let mut me = pose;
            for _ in 0..steps {
                let from = cell_of(&me);
                let near = (i64::from(owner[0]) - i64::from(from[0]))
                    .abs()
                    .max((i64::from(owner[2]) - i64::from(from[2])).abs())
                    <= HOUND_FOLLOW_CELLS;
                let [sx, _, sz] = hound_follow_step(&hound, from, owner, now_ms);
                if near || (sx == 0 && sz == 0) {
                    break;
                }
                // 斜着走不通就沿一条轴走；最多上一格、下两格。
                let next = [(sx, sz), (sx, 0), (0, sz)]
                    .into_iter()
                    .filter(|&(x, z)| x != 0 || z != 0)
                    .find_map(|(x, z)| {
                        standable_feet(g, from[0] + coord(x), from[2] + coord(z), from[1] + 1, 3)
                            .map(|f| (f, x, z))
                    });
                let Some(([x, y, z], dx, dz)) = next else {
                    break;
                };
                me = ActorPose {
                    pos_mm: [x * 1_000 + 500, y * 1_000, z * 1_000 + 500],
                    vel_mm_s: [0; 3],
                    yaw_mdeg: yaw_of(dx, dz),
                };
            }
            if me != pose {
                out.poses.push((id, me));
            }
            let last = self.bark_at.get(&id).copied();
            let due = last.is_none_or(|t| now_ms >= t.saturating_add(HOUND_BARK_GAP_MS));
            if due {
                if let Some(bark) = hound_bark(&hound, cell_of(&me), &hostiles, now_ms) {
                    self.bark_at.insert(id, now_ms);
                    out.barks.push(HoundBark { hound: id, bark });
                }
            }
        }
        out
    }
}
