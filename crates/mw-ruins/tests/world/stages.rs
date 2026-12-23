use crate::*;
use mw_world::{coord, BlockId, ChunkPos, Coord, Registry, AIR};
use mw_worldgen::{digest, ChunkAccess, Palette, Slab, Stage, WorkDispatch, WorldGen};

struct ScopedDispatch(usize);

impl WorkDispatch for ScopedDispatch {
    fn for_each<T: Send>(&self, items: &mut [T], f: impl Fn(&mut T) + Sync + Send) {
        let workers = self.0.clamp(1, items.len().max(1));
        if workers <= 1 {
            for item in items {
                f(item);
            }
            return;
        }
        let step = items.len().div_ceil(workers);
        let f = &f;
        std::thread::scope(|sc| {
            for part in items.chunks_mut(step) {
                sc.spawn(move || {
                    for item in part {
                        f(item);
                    }
                });
            }
        });
    }
}

fn palette() -> Palette {
    Palette::register(&mut Registry::new()).unwrap()
}
fn ruins() -> RuinStage {
    RuinStage {
        cfg: RuinConfig::default(),
        blocks: RuinBlocks {
            air: AIR,
            brick: BlockId(2000),
            brick_cracked: BlockId(2001),
            floor: BlockId(2002),
            pillar: BlockId(2003),
            stair: BlockId(2004),
            chest: BlockId(2005),
            marker: BlockId(2006),
            doors: [BlockId(2007), BlockId(2008), BlockId(2009)],
            hidden_door: BlockId(2010),
            archives: [BlockId(2011), BlockId(2012), BlockId(2013)],
        },
    }
}
fn islands() -> IslandStage {
    let group = |id| [BlockId(id), BlockId(id + 1), BlockId(id + 2)];
    IslandStage {
        cfg: IslandConfig::default(),
        blocks: IslandBlocks {
            rock: group(2030),
            soil: group(2040),
            ore: group(2050),
            core: group(2060),
            cluster: group(2070),
            specialty: group(2080),
            outcrop: [Some(BlockId(2090)), Some(BlockId(2091)), None],
        },
    }
}

fn ordered(g: &WorldGen, center: [i32; 3]) {
    let mut positions = vec![];
    for x in -2..=2 {
        for y in -2..=2 {
            for z in -2..=2 {
                positions.push(ChunkPos::new(
                    coord(x + center[0]),
                    coord(y + center[1]),
                    coord(z + center[2]),
                ));
            }
        }
    }
    let mut expected: Vec<_> = positions
        .iter()
        .map(|p| (*p, digest(&g.chunk(*p))))
        .collect();
    let r = SeededRolls { seed: g.seed };
    for i in (1..expected.len()).rev() {
        expected.swap(i, usize::from(r.roll(9, i as i64, 0, 0)) % (i + 1));
    }
    let shuffled: Vec<_> = expected
        .iter()
        .map(|&(p, h)| {
            assert_eq!(digest(&g.chunk(p)), h);
            p
        })
        .collect();
    for threads in [1, 2, 4, 8] {
        for (chunk, (_, h)) in g
            .chunks_with(&shuffled, &ScopedDispatch(threads))
            .iter()
            .zip(&expected)
        {
            assert_eq!(digest(chunk), *h, "threads {threads}");
        }
    }
}

#[test]
fn parallel_chunk_order() {
    for seed in 1..=5 {
        let mut land = WorldGen::standard(seed, palette());
        land.insert_after("trees", Box::new(ruins()));
        assert!(land
            .stage_names()
            .windows(3)
            .any(|w| w == ["trees", "ruins", "fluid-markers"]));
        land.stages.retain(|s| s.name() == "ruins");
        land.height = Box::new(Flat(70));
        let sky = island_worldgen(seed, palette(), islands());
        assert_eq!(sky.stage_names(), ["islands"]);
        ordered(&land, [0; 3]);
        ordered(&sky, [0; 3]);
        // 默认高度在原点上方，另在有结构的单元上并行重放。
        let r = SeededRolls { seed };
        let a = (0..)
            .find_map(|x| anchor_in_cell(&RuinConfig::default(), &r, &Flat(70), seed, x, 0))
            .unwrap();
        ordered(&land, [a.x as i32 / 16, 4, a.z as i32 / 16]);
        let [x, y, z] = (0..)
            .find_map(|x| island_in_cell(&IslandConfig::default(), &r, x, 0))
            .unwrap()
            .center;
        ordered(&sky, [x as i32 / 16, y as i32 / 16, z as i32 / 16]);
    }
}

struct Guard(Slab);
impl ChunkAccess for Guard {
    fn origin(&self) -> (i64, i64, i64) {
        self.0.origin()
    }
    fn get(&self, x: i64, y: i64, z: i64) -> Option<BlockId> {
        self.0.get(x, y, z)
    }
    fn set(&mut self, x: i64, y: i64, z: i64, id: BlockId) -> bool {
        assert!(y > 0 && self.0.set(x, y, z, id));
        true
    }
}

fn compare(
    g: &WorldGen,
    stage: &dyn Stage,
    center: [i64; 3],
    at: impl Fn(i64, i64, i64) -> Option<BlockId>,
) {
    let [u, v, w] = center.map(|c| c.div_euclid(16) as i32);
    let fill = BlockId(3000);
    let mut touched = 0;
    for i in u - 2..=u + 2 {
        for j in v - 2..=v + 1 {
            for k in w - 2..=w + 2 {
                let mut slab = Guard(Slab::new(ChunkPos::new(coord(i), coord(j), coord(k)), fill));
                stage.apply(&g.ctx(), &mut slab);
                let (ox, oy, oz) = slab.origin();
                let mut changed = false;
                for x in ox..ox + 16 {
                    for y in oy..oy + 16 {
                        for z in oz..oz + 16 {
                            let id = if y > 0 {
                                at(x, y, z).unwrap_or(fill)
                            } else {
                                fill
                            };
                            changed |= id != fill;
                            assert_eq!(slab.get(x, y, z), Some(id), "{x},{y},{z}");
                        }
                    }
                }
                touched += i32::from(changed);
            }
        }
    }
    assert!(touched >= 2);
}

#[test]
fn cross_chunk_reference_and_protected_cells() {
    let r = SeededRolls { seed: 7 };
    let mut g = WorldGen::standard(r.seed, palette());
    for h in [70, 9] {
        g.height = Box::new(Flat(h));
        let mut land = ruins();
        land.cfg.present = 10000;
        land.cfg.min_surface = 0;
        let a = anchor_in_cell(&land.cfg, &r, &Flat(h), r.seed, -1, 0).unwrap();
        let p = plan_ruin(a, &r, -1, 0);
        compare(&g, &land, [a.x, h, a.z], |x, y, z| {
            ruin_block_at(&p, &r, x, y, z).map(|b| land.blocks.id(b))
        });
        let mut sky = islands();
        sky.cfg = IslandConfig {
            present: 10000,
            y_min: h,
            y_max: h,
            r_min: 20,
            t_min: 10,
            ..Default::default()
        };
        let island = island_in_cell(&sky.cfg, &r, -1, 0).unwrap();
        compare(&g, &sky, island.center, |x, y, z| {
            island_block_at(&island, &r, x, y, z).map(|b| sky.blocks.id(island.theme, b))
        });
    }
}

#[test]
fn entrance_survives_trees_and_surface_markers() {
    let r = SeededRolls { seed: 5 };
    let mut g = WorldGen::standard(r.seed, palette());
    g.height = Box::new(Flat(70));
    let mut stage = ruins();
    stage.cfg.present = 10000;
    g.insert_after("trees", Box::new(stage));
    let a = anchor_in_cell(&stage.cfg, &r, &Flat(70), r.seed, 0, 0).unwrap();
    let p = plan_ruin(a, &r, 0, 0);
    for u in (a.x - 1) / 16..=(a.x + 1) / 16 {
        for v in (a.z - 1) / 16..=(a.z + 1) / 16 {
            let pos = ChunkPos::new(u as Coord, 4, v as Coord);
            let slab = Slab {
                pos,
                chunk: g.chunk(pos),
            };
            for x in a.x - 1..=a.x + 1 {
                for z in a.z - 1..=a.z + 1 {
                    for y in 66..=73 {
                        if let Some(id) = slab.get(x, y, z) {
                            assert_eq!(
                                id,
                                stage.blocks.id(ruin_block_at(&p, &r, x, y, z).unwrap())
                            );
                        }
                    }
                }
            }
        }
    }
}
