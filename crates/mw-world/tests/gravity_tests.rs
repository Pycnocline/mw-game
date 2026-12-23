use mw_world::*;

const STONE: BlockId = BlockId(1);
const SAND: BlockId = BlockId(2);
const WATER: BlockId = BlockId(3);
const TORCH: BlockId = BlockId(4);

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef {
        falling: true,
        ..BlockDef::solid("base:sand", 2)
    })
    .unwrap();
    r.register(BlockDef {
        opaque: false,
        solid: false,
        liquid: true,
        translucent: true,
        ..BlockDef::solid("base:water", 3)
    })
    .unwrap();
    r.register(BlockDef {
        opaque: false,
        solid: false,
        ..BlockDef::solid("base:torch", 4)
    })
    .unwrap();
    r
}

/// y < 8 是石头的地面。
fn world() -> World {
    let mut w = World::new();
    for z in -1..=1 {
        for x in -1..=1 {
            for y in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    for z in 0..4 {
        for x in 0..4 {
            for y in 0..8 {
                w.set_block(BlockPos::new(x, y, z), STONE);
            }
        }
    }
    w.drain_events();
    w
}

fn p(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

/// 把世界事件喂给重力，再一直走到没有待查格为止。
fn settle(w: &mut World, g: &mut Gravity, r: &Registry) -> Vec<Fall> {
    let mut all = Vec::new();
    for _ in 0..200 {
        g.observe(&w.drain_events());
        if g.pending() == 0 {
            break;
        }
        all.extend(g.step(w, r, 64));
    }
    all
}

#[test]
fn sand_placed_in_the_air_falls_onto_the_ground() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    w.set_block(p(1, 12, 1), SAND);
    let falls = settle(&mut w, &mut g, &r);
    assert_eq!(w.block(p(1, 8, 1)), Some(SAND));
    assert_eq!(w.block(p(1, 12, 1)), Some(AIR));
    assert_eq!(falls.len(), 4, "12 到 8 落四格");
    assert!(falls.iter().all(|f| matches!(f, Fall::Moved { .. })));
}

#[test]
fn a_column_falls_together_and_keeps_its_order() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    for y in 10..13 {
        w.set_block(p(2, y, 2), SAND);
    }
    settle(&mut w, &mut g, &r);
    for y in 8..11 {
        assert_eq!(w.block(p(2, y, 2)), Some(SAND), "y={y}");
    }
    assert_eq!(w.block(p(2, 11, 2)), Some(AIR));
}

#[test]
fn removing_the_support_drops_the_sand_above() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    w.set_block(p(1, 8, 1), SAND);
    settle(&mut w, &mut g, &r);
    assert_eq!(w.block(p(1, 8, 1)), Some(SAND), "有石头托着不动");
    w.set_block(p(1, 7, 1), AIR);
    settle(&mut w, &mut g, &r);
    assert_eq!(w.block(p(1, 7, 1)), Some(SAND), "落进挖空的一格");
    assert_eq!(w.block(p(1, 8, 1)), Some(AIR));
}

#[test]
fn sand_sinks_through_water_and_pushes_it_out() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    for y in 8..11 {
        w.set_block(p(0, y, 0), WATER);
    }
    w.set_block(p(0, 11, 0), SAND);
    settle(&mut w, &mut g, &r);
    assert_eq!(w.block(p(0, 8, 0)), Some(SAND));
    assert_eq!(w.block(p(0, 9, 0)), Some(AIR));
}

#[test]
fn sand_landing_on_a_torch_breaks_into_an_item() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    w.set_block(p(3, 8, 3), TORCH);
    w.set_block(p(3, 11, 3), SAND);
    let falls = settle(&mut w, &mut g, &r);
    assert_eq!(w.block(p(3, 9, 3)), Some(AIR), "沙没有留下");
    assert_eq!(w.block(p(3, 8, 3)), Some(TORCH), "火把还在");
    assert_eq!(
        falls.last(),
        Some(&Fall::Broke {
            at: p(3, 9, 3),
            block: SAND
        })
    );
}

#[test]
fn sand_stays_put_when_the_chunk_below_is_not_loaded() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    w.set_block(p(0, -16, 0), SAND);
    let falls = settle(&mut w, &mut g, &r);
    assert!(falls.is_empty());
    assert_eq!(w.block(p(0, -16, 0)), Some(SAND));
}

#[test]
fn the_budget_limits_work_per_step() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    w.set_block(p(1, 12, 1), SAND);
    g.observe(&w.drain_events());
    let falls = g.step(&mut w, &r, 1);
    assert_eq!(falls.len(), 1, "一次只处理一格，沙只落一格");
    assert_eq!(w.block(p(1, 11, 1)), Some(SAND));
}

#[test]
fn non_falling_blocks_are_never_moved() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    w.set_block(p(1, 12, 1), STONE);
    assert!(settle(&mut w, &mut g, &r).is_empty());
    assert_eq!(w.block(p(1, 12, 1)), Some(STONE));
}

#[test]
fn each_step_moves_sand_and_columns_down_at_most_one_cell() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    for y in 11..=13 {
        w.set_block(p(2, y, 2), SAND);
    }
    g.observe(&w.drain_events());
    // 独立推导：石头地面在 y = 7 以下，第 step 步后整根沙柱位于 [11 - step, 13 - step]。
    for step in 1..=3 {
        let falls = g.step(&mut w, &r, 64);
        assert_eq!(falls.len(), 3, "第 {step} 步三格各落一格");
        for y in (11 - step)..=(13 - step) {
            assert_eq!(w.block(p(2, y, 2)), Some(SAND), "第 {step} 步 y={y}");
        }
        assert_eq!(w.block(p(2, 14 - step, 2)), Some(AIR));
    }
    assert!(g.step(&mut w, &r, 64).is_empty());
    assert_eq!(g.pending(), 0);
}

#[test]
fn sand_falls_one_cell_per_step_before_breaking_on_a_torch() {
    let (r, mut w, mut g) = (registry(), world(), Gravity::new());
    w.set_block(p(3, 8, 3), TORCH);
    w.set_block(p(3, 11, 3), SAND);
    g.observe(&w.drain_events());
    assert_eq!(
        g.step(&mut w, &r, 64),
        vec![Fall::Moved {
            from: p(3, 11, 3),
            to: p(3, 10, 3),
            block: SAND
        }]
    );
    assert_eq!(
        g.step(&mut w, &r, 64),
        vec![Fall::Moved {
            from: p(3, 10, 3),
            to: p(3, 9, 3),
            block: SAND
        }]
    );
    assert_eq!(
        g.step(&mut w, &r, 64),
        vec![Fall::Broke {
            at: p(3, 9, 3),
            block: SAND
        }]
    );
    assert_eq!(w.block(p(3, 8, 3)), Some(TORCH));
    assert_eq!(g.pending(), 0);
}
