//! 别的包登记的稀有矿：深度、稀有度、确定性。
use mw_world::{coord, BlockDef, BlockId, ChunkPos, ChunkSource, Coord, Registry};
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

fn count(g: &WorldGen, id: BlockId) -> (usize, Coord, Coord) {
    let (mut n, mut lo, mut hi) = (0, Coord::MAX, Coord::MIN);
    for cz in -6..6 {
        for cx in -6..6 {
            for cy in 0..4 {
                let c = g.generate(ChunkPos::new(cx, cy, cz));
                for (l, b) in c.iter() {
                    if b == id {
                        n += 1;
                        let y = cy * 16 + coord(i32::from(l.y));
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
fn rare_ores_respect_supplied_depths_and_frequencies() {
    let (g, a, b) = gen(5);
    let (na, lo_a, hi_a) = count(&g, a);
    let (nb, lo_b, hi_b) = count(&g, b);
    assert!(na > 50, "rare_a {na}");
    assert!(nb > 5, "rare_b {nb}");
    assert!(nb * 2 < na, "rare_b should be rarer: {nb} vs {na}");
    assert!(lo_a >= 6 && hi_a <= 46, "rare_a y {lo_a}..{hi_a}");
    assert!(lo_b >= 2 && hi_b <= 24, "rare_b y {lo_b}..{hi_b}");
}

#[test]
fn without_rare_ores_the_stage_changes_nothing_and_results_repeat() {
    let (g, _, _) = gen(5);
    let (h, _, _) = gen(5);
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let plain = WorldGen::standard(5, palette.clone());
    let mut without_stage = WorldGen::standard(5, palette);
    without_stage
        .stages
        .retain(|stage| stage.name() != "rare-ores");
    assert_eq!(plain.stages.len(), without_stage.stages.len() + 1);
    for cx in -2..2 {
        let p = ChunkPos::new(cx, 1, 0);
        let (x, y) = (g.generate(p), plain.generate(p));
        assert_eq!(x, h.generate(p));
        let differing = x.iter().zip(y.iter()).filter(|(a, b)| a.1 != b.1).count();
        assert!(differing < 400, "chunk differs in {differing} cells");
        // 未传入矿种时，保留空阶段与移除整个阶段应逐格相同。
        assert_eq!(y, without_stage.generate(p));
    }
}
