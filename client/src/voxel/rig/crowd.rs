//! 一大群机器的会动部件：形状建一次，每帧只算姿态，远近分档，看不见的不算。

use super::{occlude, solid, Group, Placed, Rig, Slots, UNITS};
use crate::voxel::parts::{PartFrame, PartInstance, PartRun};
use crate::voxel::{Frustum, MeshPart};
use glam::{Mat3, Mat4, Quat, Vec3};
use std::collections::BTreeMap;

/// 部件半径与距离之比大于它时用细形状，并且投影子。一格大的部件约 20 格内。
const FINE: f32 = 1. / 40.;
/// 小于它时在画面上只剩两三个像素，不画。
const GONE: f32 = 1. / 400.;

/// 一份活大约多少台，少于这么多不值得开线程。
const SHARE: usize = 1000;
/// 最多分几份，给区块和模拟的线程留地方。
const MAX_SHARES: usize = 4;

/// 一台摆在世界里的机器。
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    /// 稳定编号，同一台机器每帧相同。
    pub id: u64,
    /// 造型编号，来自 [`Crowd::find`]。
    pub rig: u32,
    pub placed: Placed,
}

/// 从哪里看。
#[derive(Clone, Copy, Debug)]
pub struct Viewpoint {
    pub eye: Vec3,
    pub frustum: Frustum,
}

struct Part {
    group: Group,
    /// 细形状的编号；粗形状紧跟其后。
    shape: u32,
    /// 静止时包围盒的半对角线，造型单位。
    radius: f32,
}

struct Kind {
    rig: Rig,
    parts: Vec<Part>,
}

/// 全部造型的会动部件。
#[derive(Default)]
pub struct Crowd {
    kinds: Vec<Kind>,
    names: BTreeMap<String, u32>,
    shapes: Vec<MeshPart>,
    /// 每份活各自的装箱，留着下一帧接着用。
    shares: Vec<Share>,
}

/// 一份活算出的部件。
#[derive(Default)]
struct Share {
    /// 每个形状这一帧的实例，分只投影、又投影又可见、只可见三类。
    bins: Vec<[Vec<PartInstance>; 3]>,
    order: Print,
}

impl Crowd {
    /// 只含会动的部件，机身由调用方用 [`Rig::still`] 并进区块网格。`slots` 是贴图名到驻留槽位的表。
    pub fn new(rigs: &BTreeMap<String, Rig>, slots: &Slots) -> Self {
        Self::build(rigs, slots, false)
    }

    /// 机身也当部件画，适合会随时放下、拆走的机器。
    pub fn whole(rigs: &BTreeMap<String, Rig>, slots: &Slots) -> Self {
        Self::build(rigs, slots, true)
    }

    fn build(rigs: &BTreeMap<String, Rig>, slots: &Slots, bodies: bool) -> Self {
        let mut crowd = Self::default();
        for (name, rig) in rigs {
            let bodies = if bodies {
                still_groups(rig)
            } else {
                Vec::new()
            };
            let moving = rig.groups.iter().filter(|g| !g.ops.is_empty());
            let parts = bodies
                .iter()
                .chain(moving)
                .map(|g| crowd.part(g, slots))
                .collect();
            let rig = rig.clone();
            crowd.names.insert(name.clone(), crowd.kinds.len() as u32);
            crowd.kinds.push(Kind { rig, parts });
        }
        crowd
    }

    fn part(&mut self, group: &Group, slots: &Slots) -> Part {
        let shape = self.shapes.len() as u32;
        for coarse in [false, true] {
            let mut mesh = MeshPart::default();
            let around = group
                .ops
                .is_empty()
                .then(|| occlude::Around::of(std::iter::once(group)));
            for s in &group.solids {
                let style = solid::Style {
                    slots,
                    light: [0; 2],
                    near: around.as_ref(),
                    coarse,
                };
                solid::push(s, Mat4::IDENTITY, &style, &mut mesh);
            }
            self.shapes.push(mesh);
        }
        let points = || {
            let fine = &self.shapes[shape as usize].vertices;
            fine.iter().map(|v| Vec3::from(v.pos))
        };
        let lo = points().fold(Vec3::MAX, Vec3::min);
        let hi = points().fold(Vec3::MIN, Vec3::max);
        Part {
            group: group.clone(),
            shape,
            radius: (hi - lo).length() / 2.,
        }
    }

    /// 造型编号。
    pub fn find(&self, name: &str) -> Option<u32> {
        self.names.get(name).copied()
    }

    /// 按编号取造型。
    pub fn rig(&self, id: u32) -> Option<&Rig> {
        self.kinds.get(id as usize).map(|k| &k.rig)
    }

    /// 要上传一次的全部形状，下标就是形状编号。
    pub fn shapes(&self) -> &[MeshPart] {
        &self.shapes
    }

    /// 算出这一帧的部件，写进 `out`。机器多时分给几个线程，结果和机器的先后一致。
    pub fn pose(&mut self, stands: &[Stand], view: &Viewpoint, out: &mut PartFrame) {
        out.clear();
        let shares = stands.len().div_ceil(SHARE).clamp(1, MAX_SHARES);
        self.shares.resize_with(shares, Share::default);
        let (kinds, shapes) = (&self.kinds, self.shapes.len());
        let each = stands.len().div_ceil(shares).max(1);
        let mut work = self.shares.iter_mut().zip(
            stands
                .chunks(each)
                .chain(std::iter::repeat(&[] as &[Stand])),
        );
        let first = work.next();
        std::thread::scope(|scope| {
            for (share, stands) in work {
                scope.spawn(move || share.fill(kinds, shapes, stands, view));
            }
            if let Some((share, stands)) = first {
                share.fill(kinds, shapes, stands, view);
            }
        });
        let mut order = Print::default();
        self.shares.iter().for_each(|s| order.add(s.order.0));
        out.order = order.0;
        for shape in 0..shapes {
            let first = out.instances.len() as u32;
            let [hidden, both, plain] = [0, 1, 2].map(|bin| {
                let before = out.instances.len();
                for share in &self.shares {
                    out.instances.extend_from_slice(&share.bins[shape][bin]);
                }
                (out.instances.len() - before) as u32
            });
            let count = hidden + both + plain;
            if count > 0 {
                out.runs.push(PartRun {
                    shape: shape as u32,
                    first,
                    hidden,
                    casts: hidden + both,
                    count,
                });
            }
        }
    }
}

impl Share {
    fn fill(&mut self, kinds: &[Kind], shapes: usize, stands: &[Stand], view: &Viewpoint) {
        self.bins.resize_with(shapes, Default::default);
        self.bins.iter_mut().flatten().for_each(Vec::clear);
        self.order = Print::default();
        for s in stands {
            let Some(kind) = kinds.get(s.rig as usize) else {
                continue;
            };
            let at = Vec3::from(s.placed.at);
            let size = Vec3::from(kind.rig.size.map(|n| n as f32));
            let wide = Vec3::new(size.x.max(size.z), size.y, size.x.max(size.z));
            // 部件会伸出机身，烟会往上飘。
            let (lo, hi) = (-Vec3::splat(1.), wide + Vec3::new(1., 3., 1.));
            let (lo, hi) = turned_box(s.placed.tilt, lo, hi);
            let (lo, hi) = (at + lo, at + hi);
            let seen = view.frustum.intersects_aabb(lo.into(), hi.into());
            let away = view.eye.clamp(lo, hi).distance(view.eye).max(1.);
            if !seen && away > 48. {
                continue;
            }
            let world = kind.rig.stand(&s.placed, [0.; 3]);
            for (i, part) in kind.parts.iter().enumerate() {
                let ratio = part.radius / UNITS / away;
                let fine = ratio > FINE;
                if ratio < GONE || !(seen || fine) || !part.group.shown(s.placed.look) {
                    continue;
                }
                // 机身不动，省掉一次相乘。
                let m = if part.group.ops.is_empty() {
                    world
                } else if let Some(pose) = part.group.pose(&s.placed) {
                    world * pose
                } else {
                    continue;
                };
                let shape = part.shape + u32::from(!fine);
                let bin = match (seen, fine) {
                    (false, _) => 0,
                    (true, true) => 1,
                    (true, false) => 2,
                };
                self.bins[shape as usize][bin].push(PartInstance {
                    rows: [m.row(0), m.row(1), m.row(2)].map(|r| r.to_array().map(f64::from)),
                    light: s.placed.light,
                });
                self.order.add(s.id);
                self.order
                    .add((i as u64) << 32 | u64::from(shape) << 2 | bin as u64);
            }
        }
    }
}

/// 盒子绕原点转过以后的外框。
fn turned_box(turn: Quat, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    if turn == Quat::IDENTITY {
        return (lo, hi);
    }
    let (mid, half) = ((lo + hi) / 2., (hi - lo) / 2.);
    let axes = Mat3::from_quat(turn);
    let reach =
        axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y + axes.z_axis.abs() * half.z;
    let mid = turn * mid;
    (mid - reach, mid + reach)
}

/// 静止的组按出现的状态并成几组，一组一次画完。
fn still_groups(rig: &Rig) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for g in rig.groups.iter().filter(|g| g.ops.is_empty()) {
        match out.iter_mut().find(|o| o.when == g.when) {
            Some(same) => same.solids.extend(g.solids.iter().cloned()),
            None => out.push(g.clone()),
        }
    }
    out
}

/// 顺序敏感的指纹。
struct Print(u64);

impl Default for Print {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Print {
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}
