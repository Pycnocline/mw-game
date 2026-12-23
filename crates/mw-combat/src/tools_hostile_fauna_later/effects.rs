//! 瞬移幼体的推开与瞬移、震荡者自爆的位移。

use super::BLINKER_HIT_DAMAGE;
use crate::{judge, within};
use mw_coord::{coord, delta, Coord};

/// 攻击目标的类别，由调用方分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetClass {
    /// 爆炸类生物。
    Explosive,
    /// 其他生物与玩家。
    Other,
}

/// 瞬移幼体是否主动攻击：只攻击爆炸类生物。
pub fn blinker_attacks(target: TargetClass) -> bool {
    target == TargetClass::Explosive
}

/// 瞬移幼体一次命中的结果：不造成伤害，只推开。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlinkerHit {
    /// 伤害，恒为 0。
    pub damage: u32,
    /// 目标被推到的位置。
    pub pushed_to: [Coord; 3],
}

pub(crate) fn step(from: Coord, to: Coord) -> i32 {
    delta(to, from).signum()
}

/// 把目标沿“幼体指向目标”的方向在水平面上推开 `cells` 格，不造成伤害。
pub fn blinker_hit(me: [Coord; 3], target: [Coord; 3], cells: i32) -> BlinkerHit {
    let (mut dx, dz) = (step(me[0], target[0]), step(me[2], target[2]));
    if dx == 0 && dz == 0 {
        dx = 1;
    }
    BlinkerHit {
        damage: BLINKER_HIT_DAMAGE,
        pushed_to: [
            target[0] + coord(dx * cells),
            target[1],
            target[2] + coord(dz * cells),
        ],
    }
}

fn offset_cells(seed: u64, keys: &[u64], max: u32) -> Coord {
    let max = max.max(1);
    let r = judge(seed, keys);
    let magnitude = (r / 2 % max) as Coord + 1;
    if r % 2 == 0 {
        magnitude
    } else {
        -magnitude
    }
}

/// 受袭瞬移：在水平面随机挪 1 至 `max_cells` 格，同种子同刻结果相同。
pub fn blink_destination(me: [Coord; 3], max_cells: u32, seed: u64, tick: u64) -> [Coord; 3] {
    [
        me[0] + offset_cells(seed, &[tick, 1], max_cells),
        me[1],
        me[2] + offset_cells(seed, &[tick, 2], max_cells),
    ]
}

/// 震荡者自爆：半径内每个生物水平随机挪 1 至 `max_shift` 格，不伤害、不破坏方块。
/// 返回 `(生物编号, 新位置)`，顺序同输入；半径外的生物不出现。
pub fn shock_scatter(
    center: [Coord; 3],
    creatures: &[(u64, [Coord; 3])],
    radius: u32,
    max_shift: u32,
    seed: u64,
    tick: u64,
) -> Vec<(u64, [Coord; 3])> {
    creatures
        .iter()
        .filter(|(_, p)| within(center, *p, radius).is_some())
        .map(|&(id, p)| {
            let moved = [
                p[0] + offset_cells(seed, &[tick, id, 1], max_shift),
                p[1],
                p[2] + offset_cells(seed, &[tick, id, 2], max_shift),
            ];
            (id, moved)
        })
        .collect()
}
