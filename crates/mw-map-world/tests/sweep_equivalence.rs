//! Refreshing only the marked columns ends up with the same map as re-reading the whole
//! square, through random edits, chunk loads and unloads, walking, climbing and teleports.

mod full_scan;

use full_scan::{FullScan, Loaded};
use mw_coord::coord;
use mw_map::{MapCache, Sweep};
use mw_map_world::{mark_event, mark_height, WorldColumns};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, LocalPos, Registry, World, AIR};

const RADIUS: i32 = 20;

fn registry() -> (Registry, Vec<BlockId>) {
    let mut reg = Registry::new();
    let water = BlockDef {
        liquid: true,
        solid: false,
        ..BlockDef::solid("base:water", 3)
    };
    let torch = BlockDef {
        solid: false,
        ..BlockDef::solid("base:torch", 4)
    };
    let defs = [
        BlockDef::solid("base:stone", 1),
        BlockDef::solid("base:sand", 2),
        water,
        torch,
    ];
    let mut ids: Vec<_> = defs.into_iter().map(|d| reg.register(d).unwrap()).collect();
    ids.push(AIR);
    (reg, ids)
}

/// Mostly uniform chunks, some with scattered blocks.
fn chunk(ids: &[BlockId], roll: &mut impl FnMut(u64) -> u64) -> Chunk {
    let mut c = Chunk::filled(match roll(6) {
        0 => ids[0],
        1 => ids[2],
        _ => AIR,
    });
    if roll(2) == 0 {
        for _ in 0..roll(60) {
            let at = LocalPos::new(roll(16) as u8, roll(16) as u8, roll(16) as u8);
            c.set(at, ids[roll(ids.len() as u64) as usize]);
        }
    }
    c
}

fn run(seed: u64) {
    let (reg, ids) = registry();
    let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut roll = move |n: u64| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng >> 20) % n
    };
    let mut world = World::new();
    let (mut old, mut new) = (FullScan::default(), MapCache::default());
    let mut sweep = Sweep::new(RADIUS);
    let (mut at, mut y) = ((0i32, 0i32), 64i32);
    let (mut idle, mut seen) = (0, 0);
    for step in 0..120 {
        let still = step > 0 && roll(4) == 0;
        if !still {
            for _ in 0..roll(12) {
                let c = ChunkPos::new(
                    coord(at.0.div_euclid(16) + roll(5) as i32 - 2),
                    coord((y.div_euclid(16)) + roll(17) as i32 - 11),
                    coord(at.1.div_euclid(16) + roll(5) as i32 - 2),
                );
                match roll(4) {
                    0 => drop(world.remove_chunk(c)),
                    1 | 2 => world.insert_chunk(c, chunk(&ids, &mut roll)),
                    _ => {
                        let o = c.origin();
                        let p: BlockPos =
                            o.offset([roll(16) as i32, roll(16) as i32, roll(16) as i32]);
                        world.set_block(p, ids[roll(ids.len() as u64) as usize]);
                    }
                }
            }
            match roll(12) {
                0 => at = (roll(400) as i32 - 200, roll(400) as i32 - 200),
                1 => y += roll(600) as i32 - 300,
                2..=6 => at = (at.0 + roll(5) as i32 - 2, at.1 + roll(5) as i32 - 2),
                7..=9 => y += roll(41) as i32 - 20,
                _ => {}
            }
        }
        let src = Loaded(&world, &reg);
        let old_y = sweep.near_y();
        sweep.aim((coord(at.0), coord(at.1)), y);
        mark_height(&mut sweep, &src, old_y);
        let events = world.pending_events().to_vec();
        for e in &events {
            mark_event(&mut sweep, e);
        }
        if still {
            assert_eq!(
                sweep.pending(),
                0,
                "seed {seed} step {step}: still but queued"
            );
            idle += 1;
        }
        // The reference needs one full lap; the sweep drains its queue in small budgets.
        let side = (RADIUS * 2 + 1) as usize;
        old.scan(&world, &reg, at, y, RADIUS, side * side);
        while sweep.pending() > 0 {
            new.refresh(&mut sweep, &WorldColumns(&src), 97);
        }
        world.drain_events();
        assert_eq!(new.len(), old.cols.len(), "seed {seed} step {step}");
        for (&(x, z), c) in &old.cols {
            assert_eq!(
                new.get(coord(x), coord(z)),
                Some(*c),
                "seed {seed} step {step} ({x}, {z})"
            );
        }
        seen = old.cols.len();
    }
    assert!(
        idle > 0 && seen > 1000,
        "seed {seed} did not exercise the map"
    );
}

#[test]
fn marked_columns_match_a_full_rescan() {
    std::thread::scope(|s| {
        for t in 0..4 {
            s.spawn(move || (0..8).for_each(|i| run(1 + t * 8 + i)));
        }
    });
}
