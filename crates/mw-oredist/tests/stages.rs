use mw_oredist::*;
use mw_worldgen::{
    hash::{below, hash3},
    palette::BlockId,
    ChunkAccess, GenCtx, Palette, Stage, WorldGen,
};
use std::collections::{BTreeMap, BTreeSet};

type Pos = [i64; 3];

// 记录所有写入，未修改的 16³ 格保持填充值。越出区块或重复写入直接报错。
struct Checked {
    origin: Pos,
    initial: BlockId,
    writes: BTreeMap<Pos, BlockId>,
}
impl ChunkAccess for Checked {
    fn origin(&self) -> (i64, i64, i64) {
        let [x, y, z] = self.origin;
        (x, y, z)
    }
    fn get(&self, x: i64, y: i64, z: i64) -> Option<BlockId> {
        let p = [x, y, z];
        if !(0..3).all(|i| (self.origin[i]..self.origin[i] + 16).contains(&p[i])) {
            return None;
        }
        Some(*self.writes.get(&p).unwrap_or(&self.initial))
    }
    fn set(&mut self, x: i64, y: i64, z: i64, id: BlockId) -> bool {
        assert!(self.get(x, y, z).is_some());
        assert!(self.writes.insert([x, y, z], id).is_none());
        true
    }
}

fn world(seed: i64) -> WorldGen {
    WorldGen::standard(seed, Palette::register(&mut Default::default()).unwrap())
}

#[test]
fn unique_scatter_and_column_order() {
    let near = &builtin_tables().unwrap()[1];
    let mut stage = ScatterStage::from_table(near, BlockId(900)).unwrap();
    stage.tables.retain(|b| b.0 == Band::Mid);
    let salt = stage.salt + 1;
    for seed in 1..=20 {
        let g = world(seed);
        let col = [-4, 2];
        let points = scatter_points(seed, salt, col, (24, 47), 4);
        assert_eq!(points, scatter_points(seed, salt, col, (24, 47), 4));
        assert_eq!(points.len(), 4);
        assert!(points.iter().all(|&[x, y, z]| (-64..-48).contains(&x)
            && (24..=47).contains(&y)
            && (32..48).contains(&z)));
        let expected: BTreeSet<_> = points.into_iter().collect();
        assert_eq!(expected.len(), 4);
        for order in [[16, 32], [32, 16]] {
            let mut found = BTreeSet::new();
            for y in order {
                let mut chunk = Checked {
                    origin: [-64, y, 32],
                    initial: g.palette.stone,
                    writes: BTreeMap::new(),
                };
                stage.apply(&g.ctx(), &mut chunk);
                for (p, b) in chunk.writes {
                    assert_eq!(b, stage.block);
                    found.insert(p);
                }
            }
            assert_eq!(found, expected);
        }
    }
    assert_eq!(
        scatter_points(1, salt, [0, 0], (5, 5), 256)
            .into_iter()
            .collect::<BTreeSet<_>>()
            .len(),
        256
    );
}

fn expected(seed: i64, c: &Clump, s: &ClumpStage) -> BTreeMap<Pos, BlockId> {
    let mut out = BTreeMap::new();
    assert!((20..=80).contains(&c.cells.len()));
    assert!(c.cells.windows(2).all(|w| w[0] < w[1]));
    assert!(c.cells.contains(&c.anchor));
    let mut reached = BTreeSet::from([c.anchor]);
    let mut stack = vec![c.anchor];
    while let Some(p) = stack.pop() {
        assert!((0..3).all(|i| p[i].abs_diff(c.anchor[i]) <= 5));
        let mut crust = false;
        for axis in 0..3 {
            for step in [-1, 1] {
                let mut q = p;
                q[axis] += step;
                if !c.cells.contains(&q) {
                    crust = true;
                } else if reached.insert(q) {
                    stack.push(q);
                }
            }
        }
        assert_eq!(c.is_crust(p), crust);
        let ore = below(hash3(seed, 0x434c_0007, p[0], p[1], p[2]), 10000) < 6000;
        let block = if crust {
            s.crust
        } else if ore {
            s.ore[c.kind as usize]
        } else {
            s.rock
        };
        out.insert(p, block);
    }
    assert_eq!(out.len(), c.cells.len());
    out
}

#[test]
fn bounded_connected_clumps_and_exact_render() {
    let t = &builtin_tables().unwrap()[5];
    let stage = ClumpStage::from_table(
        t,
        BlockId(1000),
        BlockId(1001),
        [BlockId(1010), BlockId(1011), BlockId(1012), BlockId(1013)],
    )
    .unwrap();
    let mut kinds = BTreeSet::new();
    for seed in 1..=20 {
        let g = world(seed);
        for i in -4..=4 {
            for j in -4..=4 {
                for k in -4..=4 {
                    let cell = [i, j, k];
                    let Some(c) = clump_cells(seed, cell) else {
                        continue;
                    };
                    let want = expected(seed, &c, &stage);
                    kinds.insert(c.kind);
                    // 摘取每团占用的所有区块，比较全部写入和未写入位置。
                    let origins: BTreeSet<_> = want
                        .keys()
                        .map(|p| p.map(|v| v.div_euclid(16) * 16))
                        .collect();
                    let mut found = BTreeMap::new();
                    for origin in origins.iter().rev() {
                        let mut chunk = Checked {
                            origin: *origin,
                            initial: g.palette.air,
                            writes: BTreeMap::new(),
                        };
                        stage.apply(&g.ctx(), &mut chunk);
                        found.extend(chunk.writes);
                    }
                    assert_eq!(found, want);
                }
            }
        }
    }
    assert_eq!(kinds, BTreeSet::from([0, 1, 2, 3]));
}

// 借生成器的出生点查询取得真正的 Slab，避免测试为了构造 ChunkPos 增加直接依赖。
// 平地高度 79，脚下和头顶分别命中两个区块。
#[test]
fn full_rock_slabs() {
    use mw_worldgen::{find_spawn, terrain::HeightSource, SpawnPreset};
    use std::sync::{Arc, Mutex};
    struct Flat;
    impl HeightSource for Flat {
        fn surface(&self, _: i64, _: i64, _: i64) -> i64 {
            79
        }
    }
    struct Probe(Arc<Mutex<BTreeSet<Pos>>>);
    impl Stage for Probe {
        fn name(&self) -> &'static str {
            "probe"
        }
        fn apply(&self, ctx: &GenCtx, slab: &mut dyn ChunkAccess) {
            let (ox, oy, oz) = slab.origin();
            if (ox, oz) != (0, 0) {
                return;
            }
            let points = || {
                (0..16)
                    .flat_map(|x| (oy..oy + 16).flat_map(move |y| (0..16).map(move |z| [x, y, z])))
            };
            for [x, y, z] in points() {
                assert!(slab.set(x, y, z, ctx.palette.stone));
            }
            let stage = ScatterStage {
                tables: vec![(Band::Mid, 4, (72, 95))],
                block: BlockId(1020),
                salt: 27,
            };
            stage.apply(ctx, slab);
            let mut found = self.0.lock().unwrap();
            for p @ [x, y, z] in points() {
                if slab.get(x, y, z) == Some(stage.block) {
                    found.insert(p);
                }
            }
        }
    }
    let mut g = world(56);
    let seen = Arc::new(Mutex::new(BTreeSet::new()));
    g.height = Box::new(Flat);
    g.stages = vec![Box::new(Probe(seen.clone()))];
    let _ = find_spawn(
        &g,
        &SpawnPreset {
            rings: 0,
            patch: 4,
            patch_radius: 8,
            ..Default::default()
        },
    );
    let want: BTreeSet<_> = scatter_points(g.seed, 28, [0, 0], (72, 95), 4)
        .into_iter()
        .collect();
    assert_eq!(want.len(), 4);
    assert_eq!(*seen.lock().unwrap(), want);
}
