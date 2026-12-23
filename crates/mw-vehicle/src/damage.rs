//! 撞击：把一次接触的总冲量摊到挨着的格子上，超过耐受的就碎。
//!
//! 用尖角撞比用平面撞更容易碎，因为分担的格子少。
use crate::cell::{Cell3, Part, DIRS};
use crate::craft::{Craft, CraftId};
use crate::grid::{mid, Grid};
use crate::skin::point;
use crate::terrain::Ground;
use crate::tune::Tune;
use rapier3d::prelude::{ColliderHandle, ColliderSet, ContactPair, NarrowPhase, Pose, Vector};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// 要拿掉的格子。都按坐标排好，与接触表的顺序无关。
#[derive(Default)]
pub(crate) struct Broken {
    pub craft: BTreeSet<(CraftId, Cell3)>,
    pub ground: BTreeSet<Cell3>,
    /// 碎掉的部分没能吸收的冲量，要还给双方：撞击点、大小和方向、冲量从谁推向谁。
    pub refund: Vec<Refund>,
    /// 这一步受了力的格子各攒了多少，下一步接着攒。
    pub strain: Strain,
}

/// 每格攒下的冲量。求解器把一次撞击分摊到好几步，只看一步会低估。
pub(crate) type Strain = BTreeMap<(Option<CraftId>, Cell3), f32>;

/// 还给双方的一份冲量：`to` 加上 `push`，`from` 减去同样多，所以总动量不变。
pub(crate) struct Refund {
    pub from: Option<CraftId>,
    pub to: Option<CraftId>,
    pub push: Vector,
    pub at: Vector,
}

/// 每步最多碎多少格，免得一次大撞拖慢一帧；剩下的下一步继续碎。
const LIMIT: usize = 512;
/// 每格分到的冲量低于这个数时不用细查。
const QUIET: f32 = 8.5;
/// 攒下的冲量每步留多少。
const FADE: f32 = 0.75;
/// 车轮两格以内的格子耐撞多少倍：轻轻一碰就掉轮子的话，车会一头栽在地上，看着像没有重力。
const AXLE: f32 = 11.5;
/// 至少这么结实的才撑得住车轮，玻璃和布照旧一碰就碎。
const FIRM: f32 = 40.0;
/// 一次接触最多查这么大的范围，格。
const SPAN: i32 = 48;

pub(crate) struct Scene<'a> {
    pub narrow: &'a NarrowPhase,
    pub colliders: &'a ColliderSet,
    pub crafts: &'a BTreeMap<CraftId, Craft>,
    pub owners: &'a HashMap<ColliderHandle, CraftId>,
    pub ground: &'a dyn Ground,
    pub tune: &'a Tune,
    pub dt: f32,
    /// 上一步的 [`Broken::strain`]。
    pub strain: &'a Strain,
}

pub(crate) fn find(s: &Scene) -> Broken {
    let mut out = Broken::default();
    if !s.tune.break_craft && !s.tune.break_ground {
        return out;
    }
    for pair in s.narrow.contact_pairs() {
        if pair.total_impulse_magnitude() > QUIET {
            crush(s, pair, &mut out);
        }
    }
    while out.craft.len() > LIMIT {
        out.craft.pop_last();
    }
    while out.ground.len() > LIMIT {
        out.ground.pop_last();
    }
    out
}

fn crush(s: &Scene, pair: &ContactPair, out: &mut Broken) {
    let hold = [pair.collider1, pair.collider2];
    let (Some(a), Some(b)) = (s.colliders.get(hold[0]), s.colliders.get(hold[1])) else {
        return;
    };
    let sides = [
        Side::new(s, hold[0], *a.position()),
        Side::new(s, hold[1], *b.position()),
    ];
    let is_loose = |x: &Side| {
        x.craft
            .is_some_and(|id| s.crafts.get(&id).is_some_and(|c| c.loose))
    };
    // 无核心下落体不自碎、不撞碎地形，也不因碰撞产生碎裂冲量返还。
    if is_loose(&sides[0]) || is_loose(&sides[1]) {
        return;
    }
    // 停着时地面托住自重的那部分不算撞击。
    let mass = sides
        .iter()
        .filter_map(|x| Some(s.crafts.get(&x.craft?)?.mass))
        .fold(f32::MAX, f32::min);
    let rest = mass * s.tune.gravity * s.dt * 1.5;
    for face in pair.solver_manifolds() {
        let whole: f32 = face.points.iter().map(|p| p.data.impulse).sum();
        let impulse = whole - rest;
        if impulse < QUIET {
            continue;
        }
        let n = face.data.normal;
        // 求解器只给接触区域的几个角，把角之间挨着的格子都找出来。
        // 接触少时，点的坐标是相对于拼出外形的那一小块，而不是整个外形。
        let base = [
            face.subshape_pos1()
                .map_or(sides[0].place, |q| sides[0].place * *q),
            face.subshape_pos2()
                .map_or(sides[1].place, |q| sides[1].place * *q),
        ];
        let pressed = || face.points.iter().filter(|p| p.data.impulse > 0.0);
        let corners = [
            pressed().map(|p| base[0] * p.local_p1).collect(),
            pressed().map(|p| base[1] * p.local_p2).collect::<Vec<_>>(),
        ];
        // 求解器会在碰到之前就开始减速，那时两边还隔着一点。
        let gap = pressed().map(|p| p.dist).fold(0.0, f32::max);
        let mut cells = [
            touching(s, [&sides[0], &sides[1]], &corners[0], n, gap),
            touching(s, [&sides[1], &sides[0]], &corners[1], -n, gap),
        ];
        for p in pressed() {
            meeting(s, &sides, base[0] * p.local_p1, (n, gap), &mut cells);
        }
        // 力传到弱的一方碎掉为止，明显更结实的一方不碎。
        let hold: [f32; 2] = std::array::from_fn(|i| strength(s, sides[i].craft, &cells[i]));
        let (mut spent, mut held) = (0.0, impulse);
        for i in 0..2 {
            if hold[i] > hold[1 - i] * 1.25 {
                continue;
            }
            let load = impulse / cells[i].len().max(1) as f32;
            for &c in &cells[i] {
                let key = (sides[i].craft, c);
                let sum = load + s.strain.get(&key).map_or(0.0, |v| v * FADE);
                let most = out.strain.entry(key).or_insert(0.0);
                *most = most.max(sum);
                held = held.max(sum * cells[i].len() as f32);
                let Some(tough) = limit(s, sides[i].craft, c).filter(|t| sum > *t) else {
                    continue;
                };
                let new = match sides[i].craft {
                    Some(id) => out.craft.insert((id, c)),
                    None => out.ground.insert(c),
                };
                if new {
                    spent += tough;
                }
            }
        }
        if spent > 0.0 {
            let left = (1.0 - spent / held).clamp(0.0, 0.9);
            for p in pressed() {
                out.refund.push(Refund {
                    from: sides[1].craft,
                    to: sides[0].craft,
                    push: n * (p.data.impulse * left),
                    at: base[0] * p.local_p1,
                });
            }
        }
    }
}

/// 一方挨着的格子平均多耐撞；不允许碎就是无穷大。
fn strength(s: &Scene, side: Option<CraftId>, cells: &[Cell3]) -> f32 {
    if cells.is_empty() {
        return f32::INFINITY;
    }
    let sum: f32 = cells
        .iter()
        .map(|&c| toughness(s, side, c).unwrap_or(f32::INFINITY))
        .sum();
    sum / cells.len() as f32
}

/// 接触的一方：载具或地形。
struct Side {
    craft: Option<CraftId>,
    place: Pose,
}

impl Side {
    fn new(s: &Scene, h: ColliderHandle, place: Pose) -> Self {
        Self {
            craft: s.owners.get(&h).copied(),
            place,
        }
    }

    fn solid(&self, s: &Scene, at: Cell3) -> bool {
        match self.craft {
            Some(id) => s
                .crafts
                .get(&id)
                .and_then(|c| c.grid.get(at))
                .is_some_and(|c| c.solid),
            None => s.ground.solid(at),
        }
    }
}

fn cell_of(p: Vector) -> Cell3 {
    [p.x, p.y, p.z].map(|v| v.floor() as i32)
}

/// 压着的角上，两边各是哪一格。只搭着一条窄边时，按格心找会漏掉。
fn meeting(
    s: &Scene,
    sides: &[Side; 2],
    p: Vector,
    (n, gap): (Vector, f32),
    out: &mut [Vec<Cell3>; 2],
) {
    let (a, b) = n.any_orthonormal_pair();
    for (u, v) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let q = p + (a * (u + v * 0.5) + b * (v - u * 0.5)) * 0.03;
        let at = [q - n * 0.3, q + n * (0.3 + gap)];
        // 搭着的边可能比这里的偏移还窄，所以两边各自找，不要求对上。
        for i in 0..2 {
            let c = cell_of(sides[i].place.inverse_transform_point(at[i]));
            if sides[i].solid(s, c) && !out[i].contains(&c) {
                out[i].push(c);
            }
        }
    }
}

/// `me` 这边贴着 `other` 的格子。`n` 朝外，从 `me` 指向 `other`。
fn touching(
    s: &Scene,
    [me, other]: [&Side; 2],
    corners: &[Vector],
    n: Vector,
    gap: f32,
) -> Vec<Cell3> {
    let inner = me.place.rotation.inverse() * n;
    let (mut lo, mut hi) = (Vector::splat(f32::MAX), Vector::splat(f32::MIN));
    for &p in corners {
        let q = me.place.inverse_transform_point(p) - inner * 0.35;
        lo = lo.min(q);
        hi = hi.max(q);
    }
    let (lo, hi) = (
        cell_of(lo - Vector::splat(0.02)),
        cell_of(hi + Vector::splat(0.02)),
    );
    let mut out = Vec::new();
    for x in lo[0]..=hi[0].min(lo[0] + SPAN) {
        for y in lo[1]..=hi[1].min(lo[1] + SPAN) {
            for z in lo[2]..=hi[2].min(lo[2] + SPAN) {
                if !me.solid(s, [x, y, z]) {
                    continue;
                }
                let p = me.place * (point(mid([x, y, z])) + inner * (0.8 + gap));
                if other.solid(s, cell_of(other.place.inverse_transform_point(p))) {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

/// 这一格的材料多耐撞；不允许碎的返回 `None`。
fn toughness(s: &Scene, side: Option<CraftId>, at: Cell3) -> Option<f32> {
    match side {
        Some(id) if s.tune.break_craft => Some(s.crafts.get(&id)?.grid.get(at)?.toughness),
        None if s.tune.break_ground => Some(s.ground.toughness(at)),
        _ => None,
    }
}

/// 要多大的冲量才碎：在 [`toughness`] 之上，撑着车轮的格子更结实。
fn limit(s: &Scene, side: Option<CraftId>, at: Cell3) -> Option<f32> {
    let own = toughness(s, side, at)?;
    let grid = side.and_then(|id| s.crafts.get(&id)).map(|c| &c.grid);
    let axle = own >= FIRM && grid.is_some_and(|g| near_wheel(g, at));
    Some(if axle { own * AXLE } else { own })
}

/// 沿着相连的格子走两步以内有没有车轮。
fn near_wheel(grid: &Grid, at: Cell3) -> bool {
    let around = |c: Cell3| DIRS.map(|d| std::array::from_fn(|i| c[i] + d[i]));
    let wheel = |c: Cell3| grid.get(c).is_some_and(|c| c.part == Part::Wheel);
    around(at)
        .into_iter()
        .any(|next| wheel(next) || grid.get(next).is_some() && around(next).into_iter().any(wheel))
}
