//! 把算好的光照写回世界，并让受边界变化影响的外侧区块重算。

use std::sync::Arc;

use super::{chunk_at, RegionLight};
use crate::coords::{ChunkPos, Face};
use crate::rows::{ROW, ROWS};
use crate::world::World;

/// 把 [`super::compute_region`] 的结果原子写回已加载的区块，返回光照实际改变的区块。
/// 写入前先校验范围内全部 27 个区块的修订号均与当前世界匹配；任何一个过期就整份丢弃，
/// 不产生部分写入，并把 `center` 重新标为待算。
/// 与世界里现有光照比较：范围边界上的格子若有变化，外侧区块也要重算（天光向下接力）。
/// 范围里已卸载的区块直接忽略。
pub fn apply_region(world: &mut World, center: ChunkPos, levels: RegionLight) -> Vec<ChunkPos> {
    let base = ChunkPos::new(center.x - 1, center.y - 1, center.z - 1);
    for (n, &rev) in levels.revisions.iter().enumerate() {
        let cp = chunk_at(base, n);
        if world.is_loaded(cp) && world.light_revision(cp) != rev {
            world.retry_light_dirty(center);
            return Vec::new();
        }
    }
    // 全部校验通过：此刻的方块就是这份光照对应的方块，记作下次增量的基线。
    for n in 0..27 {
        world.refresh_lit(chunk_at(base, n), n == 13);
    }
    let mut changed = Vec::new();
    let mut outside: Vec<ChunkPos> = Vec::new();
    for (n, data) in levels.levels.into_iter().enumerate() {
        let Some(data) = data else { continue };
        let cp = chunk_at(base, n);
        let old = world.light.get(&cp).cloned();
        if !world.is_loaded(cp) || old.as_deref() == Some(&data) {
            continue;
        }
        changed.push(cp);
        for f in Face::ALL {
            let out = cp.neighbor(f);
            let d = [out.x - base.x, out.y - base.y, out.z - base.z];
            // 只有范围最外层的外表面格子变化，才会波及范围外。
            if d.iter().any(|c| !(0..3).contains(c))
                && surface_changed(f, |r, x| {
                    old.as_ref().is_none_or(|o| o.row(r)[x] != data.row(r)[x])
                })
            {
                outside.push(out);
            }
        }
        world.store_light(cp, Arc::new(data));
    }
    for cp in outside {
        world.mark_light_dirty(cp);
    }
    changed
}

/// 区块朝 `f` 的一层格子里是否有变化。`differs(行, x)` 报告单格是否变了。
fn surface_changed(f: Face, differs: impl Fn(usize, usize) -> bool) -> bool {
    let last = ROW - 1;
    match f {
        Face::PosX => (0..ROWS).any(|r| differs(r, last)),
        Face::NegX => (0..ROWS).any(|r| differs(r, 0)),
        Face::PosY => (last * ROW..ROWS).any(|r| (0..ROW).any(|x| differs(r, x))),
        Face::NegY => (0..ROW).any(|r| (0..ROW).any(|x| differs(r, x))),
        Face::PosZ => (0..ROW).any(|y| (0..ROW).any(|x| differs(y * ROW + last, x))),
        Face::NegZ => (0..ROW).any(|y| (0..ROW).any(|x| differs(y * ROW, x))),
    }
}
