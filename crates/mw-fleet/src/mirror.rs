//! 联机时客户端手里的车队：别人开的照服务端的姿态摆，自己开的那辆先在本机走（见 [`crate::lead`]）。
//!
//! 服务端每秒约二十次给出姿态。画面落后一小段时间，在收到的两份之间过渡，
//! 所以网络忽快忽慢时车也走得平稳。
mod blocks;

use crate::catalog::Catalog;
use crate::fleet::{between, Fleet, State, RATE};
use crate::ground::{footprint, pos};
use crate::guess::Guess;
use crate::helm::{HelmAsk, HelmTell};
use crate::lead::{Fix, Lead, Scene};
use crate::seen::VehicleFrame;
use crate::slip::Slip;
use blocks::{fill, moor};
use mw_motion::Pose;
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::{Cell3, Controls, Part};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 画面最少落后多少毫秒。
const LEAST_LAG: f64 = 80.0;
/// 网络再慢，也不落后更多。
const MOST_LAG: f64 = 500.0;
/// 差了这么多毫秒就直接跳过去，不慢慢追。
const JUMP: f64 = 1000.0;
/// 新的一份迟迟不来时，照原来的速度最多再走多少毫秒。
const COAST: f64 = 150.0;
/// 每辆留多少份姿态。
const KEEP: usize = 16;
/// 前轮打满时的转角，弧度。
const LOCK: f32 = 0.6;

/// 镜像里会转的部件怎么转。
pub(crate) struct Spin {
    /// 车轮和桨，物理坐标。
    pub parts: Vec<(Cell3, Part)>,
    pub controls: Controls,
    pub roll: f32,
    pub steer: f32,
}

struct Track {
    revision: u64,
    samples: VecDeque<(f64, Pose)>,
    /// 画面和真实位置还差多少，正在抹平。
    slip: Slip,
    /// 上一帧摆在哪，是不是本机算的。
    last: Option<(bool, Pose)>,
}

/// 按服务端的说法摆放载具，每个维度一份。
#[derive(Default)]
pub struct Playback {
    tracks: BTreeMap<SpaceKey, Track>,
    /// 最近一份的时刻，和一般隔多久来一份。
    pub(crate) latest: f64,
    gap: f64,
    /// 画面走到哪一刻。
    clock: Option<f64>,
    /// 本机先画出来、还没有结果的改动。
    pub(crate) guesses: Vec<Guess>,
    lead: Option<Lead>,
}

impl Playback {
    /// 手里有哪些载具，各是第几次修订。问服务端时带上，没变的就不用再传方块。
    #[must_use]
    pub fn known(&self) -> Vec<(u32, u64)> {
        let each = self.tracks.iter();
        each.map(|(k, t)| (k.0, t.revision)).collect()
    }

    /// 全部忘掉，连同车队和空间里的那些。断线和换维度时用。
    pub fn clear(&mut self, fleet: &mut Fleet, spaces: &mut Spaces) {
        self.unguess(spaces);
        for key in std::mem::take(&mut self.tracks).into_keys() {
            fleet.berths.remove(&key);
            spaces.remove(key);
        }
        *self = Self::default();
    }

    /// 收下一份。`lookup` 按名字找方块，不认识的当空气。
    ///
    /// 返回世界里可能刚被搬走或放回方块的区块，宿主应尽快重新取一遍。
    pub fn take(
        &mut self,
        fleet: &mut Fleet,
        spaces: &mut Spaces,
        catalog: &Catalog,
        frame: &VehicleFrame,
        lookup: &dyn Fn(&str) -> Option<BlockId>,
    ) -> BTreeSet<ChunkPos> {
        let mut stirred = BTreeSet::new();
        let now = frame.now_ms as f64;
        // 服务器重开或读旧档，时间会倒退。
        if now + JUMP < self.latest {
            self.clear(fleet, spaces);
        }
        if now < self.latest {
            return stirred;
        }
        if self.latest > 0.0 && now > self.latest {
            let gap = (now - self.latest).min(MOST_LAG);
            self.gap += (gap - self.gap) * if gap > self.gap { 0.5 } else { 0.05 };
        }
        self.latest = now;
        let here: BTreeSet<SpaceKey> = frame.vehicles.iter().map(|v| SpaceKey(v.key)).collect();
        let gone: Vec<SpaceKey> = self.tracks.keys().copied().collect();
        for key in gone.into_iter().filter(|k| !here.contains(k)) {
            self.tracks.remove(&key);
            self.lead.take_if(|l| l.key == key);
            spaces.remove(key);
            if let Some(b) = fleet.berths.remove(&key) {
                stirred.extend(footprint(&b.before, b.bounds));
            }
        }
        for v in &frame.vehicles {
            let key = SpaceKey(v.key);
            if let Some(blocks) = &v.blocks {
                fill(spaces, key, blocks, lookup);
                self.recheck(spaces, key);
                let track = self.tracks.entry(key).or_insert_with(|| Track {
                    revision: v.revision,
                    samples: VecDeque::new(),
                    slip: Slip::default(),
                    last: None,
                });
                track.revision = v.revision;
                moor(fleet, spaces, catalog, v);
                if track.samples.is_empty() {
                    let b = fleet.berths.get(&key).map(|b| b.bounds);
                    stirred.extend(b.into_iter().flat_map(|b| footprint(&v.pose, b)));
                }
            }
            // 方块还没到的先不摆。
            let Some(track) = self.tracks.get_mut(&key) else {
                continue;
            };
            if let Some(lead) = self.lead.as_mut().filter(|l| l.key == key) {
                lead.trust(step_at(now), v.pose);
            }
            if track.samples.back().is_none_or(|(at, _)| *at < now) {
                track.samples.push_back((now, v.pose));
            }
            while track.samples.len() > KEEP {
                track.samples.pop_front();
            }
            if let Some(b) = fleet.berths.get_mut(&key) {
                b.core = v.core.map(pos);
                if let State::Mirrored(_, spin) = &mut b.state {
                    let [throttle, steer, lift] = v.levers;
                    spin.controls = Controls {
                        throttle,
                        steer,
                        lift,
                        brake: false,
                        manned: v.driver.is_some(),
                    };
                }
            }
        }
        self.expire(spaces);
        stirred
    }

    /// 每帧一次，在 [`Playback::show`] 之前：自己开的那辆在本机走 `dt` 秒。
    ///
    /// `seat` 是坐在哪辆上、按着什么；没在开时为 `None`，刚下来的那辆会接着算到停稳。
    pub fn drive<W: BlockAccess + ?Sized>(
        &mut self,
        scene: &Scene<'_, W>,
        seat: Option<(SpaceKey, Controls)>,
        dt: f32,
    ) {
        if let Some((key, _)) = seat {
            if self.lead.as_ref().is_none_or(|l| l.key != key) && self.tracks.contains_key(&key) {
                let step = step_at(self.latest);
                self.lead = Some(Lead::new(key, scene.fleet.physics.tune, step));
            }
        }
        self.lead.take_if(|l| seat.is_none() && l.over());
        let Some(lead) = &mut self.lead else { return };
        lead.hold(seat.map(|(_, c)| c));
        let each = self.tracks.iter().filter_map(|(&key, t)| {
            let &(at, pose) = t.samples.back()?;
            let (revision, step) = (t.revision, step_at(at));
            Some(Fix {
                key,
                revision,
                step,
                pose,
            })
        });
        let fixes: Vec<Fix> = each.collect();
        let shift = lead.advance(scene, &fixes, f64::from(dt.max(0.0)));
        if let (Some((was, is)), Some(t)) = (shift, self.tracks.get_mut(&lead.key)) {
            t.slip.absorb(&was, &is);
        }
    }

    /// 该报给服务端的按键；没在开时没有。
    #[must_use]
    pub fn helm(&self) -> Option<HelmAsk> {
        self.lead.as_ref()?.ask()
    }

    /// 服务端对按键的回答。
    pub fn hear(&mut self, tell: &HelmTell) {
        if let Some(lead) = self.lead.as_mut().filter(|l| l.key.0 == tell.key) {
            lead.hear(tell);
        }
    }

    /// 世界的一格变了，或它所在的区块刚到。
    pub fn ground_changed(&mut self, at: BlockPos) {
        if let Some(lead) = &mut self.lead {
            lead.ground_changed(at);
        }
    }

    /// 画面往前走 `dt` 秒，摆好每一辆。
    pub fn show(&mut self, fleet: &mut Fleet, dt: f32) {
        let lag = (self.gap * 1.5 + 20.0).clamp(LEAST_LAG, MOST_LAG);
        let target = self.latest - lag;
        let dt = f64::from(dt.max(0.0));
        let clock = match self.clock {
            Some(c) if (target - c).abs() < JUMP => {
                let c = c + dt * 1000.0;
                // 一点点往应该在的时刻靠，看不出快慢变化。
                c + (target - c) * (dt * 2.0).min(1.0)
            }
            _ => target,
        };
        self.clock = (!self.tracks.is_empty()).then_some(clock);
        fleet.blend = 1.0;
        let radius = f64::from(fleet.wheel_radius());
        for (key, track) in &mut self.tracks {
            while track.samples.len() > 2 && track.samples[1].0 <= clock {
                track.samples.pop_front();
            }
            let led = self.lead.as_ref().filter(|l| l.key == *key);
            let led = led.and_then(Lead::view);
            let Some(real) = led.or_else(|| at(&track.samples, clock)) else {
                continue;
            };
            if let Some((_, was)) = track.last.filter(|(l, _)| *l != led.is_some()) {
                track.slip.absorb(&was, &real);
            }
            track.last = Some((led.is_some(), real));
            track.slip.fade(dt);
            let pose = track.slip.show(&real);
            let Some(b) = fleet.berths.get_mut(key) else {
                continue;
            };
            b.before = pose;
            if let State::Mirrored(now, spin) = &mut b.state {
                *now = pose;
                let [x, _, z] = b.heading.back_way([0.0, 0.0, -1.0]);
                let way = pose.way_out([x, 0.0, z]);
                let speed: f64 = (0..3).map(|i| way[i] * pose.velocity[i]).sum();
                let turned = f64::from(spin.roll) + speed * dt / radius;
                spin.roll = (turned % std::f64::consts::TAU) as f32;
                let lock = spin.controls.steer * LOCK / (1.0 + speed.abs() as f32 * 0.07);
                let most = 3.0 * dt as f32;
                spin.steer += (lock - spin.steer).clamp(-most, most);
            }
        }
    }
}

/// 服务端时间 `ms` 时物理走完了第几步。
fn step_at(ms: f64) -> u64 {
    ms.max(0.0) as u64 * RATE / 1000
}

/// 某一刻的姿态。比最早的还早就取最早的，比最新的还晚就照速度再走一点。
fn at(samples: &VecDeque<(f64, Pose)>, clock: f64) -> Option<Pose> {
    let (last_at, last) = samples.back()?;
    if clock >= *last_at {
        let more = (clock - last_at).min(COAST) / 1000.0;
        return Some(Pose {
            at: std::array::from_fn(|i| last.at[i] + last.velocity[i] * more),
            ..*last
        });
    }
    let next = samples.iter().position(|(t, _)| *t > clock)?;
    let Some(before) = next.checked_sub(1) else {
        return Some(samples[0].1);
    };
    let ((a, from), (b, to)) = (samples[before], samples[next]);
    Some(between(&from, &to, (clock - a) / (b - a)))
}
