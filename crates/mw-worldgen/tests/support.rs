//! 重力方块兜底：生成的世界里没有悬空的沙和砂砾。

mod common;
use common::{make, region};
use mw_world::{ChunkSource, AIR};

#[test]
fn no_falling_block_hangs_over_air() {
    let mut checked = 0;
    for seed in [1, 2, 3] {
        let g = make(seed);
        let falling = [g.palette.sand, g.palette.red_sand, g.palette.gravel];
        for pos in region() {
            let c = g.generate(pos);
            for (l, b) in c.iter() {
                if !falling.contains(&b) || l.y == 0 {
                    continue;
                }
                checked += 1;
                let below = c.get(mw_world::LocalPos::new(l.x, l.y - 1, l.z));
                assert_ne!(below, AIR, "seed {seed} {pos:?} {l:?} 悬空");
            }
        }
    }
    assert!(checked > 300, "样本太少：{checked}");
}

#[test]
fn the_support_stage_runs_last() {
    let g = make(1);
    assert_eq!(g.stage_names().last(), Some(&"support"));
}
