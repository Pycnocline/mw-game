//! 眼睛看不看得见一块方块：逐个试朝外的面，路上没有实心方块挡着才算。

use crate::sense::SIDES;
use glam::Vec3;
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// 看得清的最远距离，格。
const SIGHT: f32 = 72.0;
/// 每次最多核对几条视线。
const RAYS: usize = 120;
pub(crate) fn center(p: BlockPos) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5)
}

pub(crate) fn note(
    seen: &mut BTreeMap<BlockId, BTreeSet<[i32; 3]>>,
    game: &VoxelGame,
    p: BlockPos,
) {
    if let Some(b) = game.block(p) {
        seen.entry(b).or_default().insert([p.x, p.y, p.z]);
    }
}

/// 朝外的一面：邻格不是实心的方向。
pub(crate) fn open_side(game: &VoxelGame, p: BlockPos) -> Option<[i32; 3]> {
    SIDES.into_iter().find(|d| {
        game.block(p.offset(*d))
            .is_some_and(|b| !game.registry().is_solid(b))
    })
}

/// 从眼睛到这块的中心或某个朝外的面，视线没被别的东西挡住。
fn visible(game: &VoxelGame, eye: Vec3, p: BlockPos) -> bool {
    let mid = center(p);
    let far = eye.distance(mid);
    // 和地面齐平的露头只露顶面，对着中心看会先撞上前面的地面，所以逐个看朝外的面。
    far < SIGHT
        && SIDES.into_iter().any(|d| {
            let out = Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32);
            let open = |b| !game.registry().is_solid(b);
            (eye - mid).dot(out) > 0.5
                && game.block(p.offset(d)).is_some_and(open)
                && clear_line(game, eye, mid + out * 0.49, p)
        })
}

fn clear_line(game: &VoxelGame, eye: Vec3, to: Vec3, p: BlockPos) -> bool {
    // 草和花挡不住人眼，只有实心方块才算挡。
    let reg = game.registry();
    let far = eye.distance(to);
    let dir = (to - eye) / far.max(1e-3);
    let mut last = [i32::MIN; 3];
    (0..(far / 0.2) as u32).all(|i| {
        let q = (eye + dir * (i as f32 * 0.2)).floor().as_ivec3().to_array();
        if q == last || q == [p.x, p.y, p.z] {
            return true;
        }
        last = q;
        game.block(BlockPos::new(q[0], q[1], q[2]))
            .is_some_and(|b| !reg.is_solid(b))
    })
}

/// 核对一批视线，看见的挪进 `seen`。近处的区块每次都看，远处的轮着看。
pub(crate) fn sight(
    from: &mut HashMap<[i32; 3], Vec<BlockPos>>,
    seen: &mut BTreeMap<BlockId, BTreeSet<[i32; 3]>>,
    game: &VoxelGame,
    eye: Vec3,
    home: [i32; 3],
    turn: i32,
) {
    let mut left = RAYS;
    let side = -4i32..=4;
    let all = side
        .clone()
        .flat_map(|x| (-2i32..=2).flat_map(move |y| (-4i32..=4).map(move |z| [x, y, z])));
    let near = |d: &[i32; 3]| d.iter().all(|v| v.abs() <= 1);
    let mine = |d: &[i32; 3]| {
        near(d) && (d[0] + d[1] + d[2] + turn).rem_euclid(3) == 0
            || !near(d) && (d[0] * 5 + d[1] * 3 + d[2] + turn).rem_euclid(16) == 0
    };
    for d in all.filter(mine) {
        let c = [home[0] + d[0], home[1] + d[1], home[2] + d[2]];
        let Some(list) = from.get_mut(&c) else {
            continue;
        };
        // 从上次停下的地方接着看，轮着来。
        let n = list.len().min(left).min(24);
        left -= n;
        for p in list.split_off(list.len() - n) {
            match visible(game, eye, p) {
                true => note(seen, game, p),
                false => list.insert(0, p),
            }
        }
    }
}
