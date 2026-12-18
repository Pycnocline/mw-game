//! 别的包登记的稀有矿：深度、稀有度、确定性。
use mw_world::{BlockDef, BlockId, ChunkPos, ChunkSource, Registry};
use mw_worldgen::rare_ore::RareOre;
use mw_worldgen::{Palette, WorldGen};

fn gen(seed: i64) -> (WorldGen, BlockId, BlockId) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let a = reg.register(BlockDef::solid("base:rare_a", 900)).unwrap();
    let b = reg.register(BlockDef::solid("base:rare_b", 901)).unwrap();
    let rare = vec![
        RareOre {
            block: a,
            y_min: 8,
            y_max: 44,
            permille: 90,
            radius: 2,
        },
        RareOre {
            block: b,
            y_min: 4,
            y_max: 22,
            permille: 25,
            radius: 2,
        },
    ];
    (WorldGen::standard(seed, palette.with_rare_ores(rare)), a, b)
}

fn count(g: &WorldGen, id: BlockId) -> (usize, i32, i32) {
    let (mut n, mut lo, mut hi) = (0, i32::MAX, i32::MIN);
    for cz in -6..6 {
        for cx in -6..6 {
            for cy in 0..4 {
                let c = g.generate(ChunkPos::new(cx, cy, cz));
                for (l, b) in c.iter() {
                    if b == id {
                        n += 1;
                        let y = cy * 16 + i32::from(l.y);
                        lo = lo.min(y);
                        hi = hi.max(y);
                    }
                }
            }
        }
    }
    (n, lo, hi)
}

#[test]
fn rare_ores_appear_at_their_depths_and_the_charged_one_is_rarer() {
    let (g, a, b) = gen(5);
    let (na, lo_a, hi_a) = count(&g, a);
    let (nb, lo_b, hi_b) = count(&g, b);
    assert!(na > 50, "resonite {na}");
    assert!(nb > 5, "charged {nb}");
    assert!(nb * 2 < na, "charged should be rarer: {nb} vs {na}");
    assert!(lo_a >= 6 && hi_a <= 46, "resonite y {lo_a}..{hi_a}");
    assert!(lo_b >= 2 && hi_b <= 24, "charged y {lo_b}..{hi_b}");
}

#[test]
fn without_rare_ores_the_stage_changes_nothing_and_results_repeat() {
    let (g, _, _) = gen(5);
    let (h, _, _) = gen(5);
    let mut reg = Registry::new();
    let plain = WorldGen::standard(5, Palette::register(&mut reg).unwrap());
    for cx in -2..2 {
        let p = ChunkPos::new(cx, 1, 0);
        assert_eq!(g.generate(p), h.generate(p));
        // 没有稀有矿时，和不认识它们的生成器逐格相同（除矿团占的格子外不变）。
        let (x, y) = (g.generate(p), plain.generate(p));
        let differing = x.iter().zip(y.iter()).filter(|(a, b)| a.1 != b.1).count();
        assert!(differing < 400, "chunk differs in {differing} cells");
    }
}
