//! 档案柜经 `Generators` 真正写进遗迹：查询到的每个遗迹锚点都生成出 3 个档案柜（第 1、3、4 层）。

use mw_mod_worldext::{Generators, EXTENDED};
use mw_ruins::{ruin_anchors_in, ruin_reach, RuinConfig};
use mw_world::{BlockRegistry, ChunkPos, LocalPos};

const SEED: i64 = 42;

#[test]
fn every_queried_ruin_holds_the_three_archive_cabinets() {
    let gen = Generators::new(SEED).unwrap();
    let home = gen.region(EXTENDED, "home").unwrap();
    let id = |n: &str| gen.blocks().lookup(&format!("base:{n}")).unwrap();
    let archives = ["ruin_archive", "ruin_archive_far", "ruin_archive_deep"].map(id);
    let chest = id("ruin_chest");
    let found = ruin_anchors_in(
        &RuinConfig::default(),
        SEED,
        &*home.height,
        [-600, -600],
        [600, 600],
    );
    assert!(found.len() >= 6, "{}", found.len());
    let d = ruin_reach();
    for a in found.iter().take(8) {
        let mut seen = [0; 3];
        let mut chests = 0;
        let div = |v: i64| v.div_euclid(16) as i32;
        for cy in div(a.surface - 24)..=div(a.surface + 3) {
            for cz in div(a.z - d)..=div(a.z + d) {
                for cx in div(a.x - d)..=div(a.x + d) {
                    let c = gen
                        .load_or_generate(EXTENDED, "home", ChunkPos::new(cx, cy, cz), None)
                        .unwrap();
                    for i in 0..16u8 {
                        for j in 0..16u8 {
                            for k in 0..16u8 {
                                let b = c.get(LocalPos::new(i, j, k));
                                if let Some(n) = archives.iter().position(|x| *x == b) {
                                    seen[n] += 1;
                                }
                                chests += usize::from(b == chest);
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(seen, [1, 1, 1], "{a:?}");
        // 箱子数不变：每层 2 个，共 8 个（地表以上区块里没有箱子）。
        assert_eq!(chests, 8, "{a:?}");
    }
}
