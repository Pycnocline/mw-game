//! 编辑后的光照：1/2/4 个工作线程下，稳定后的光照都与整区洪泛从头算出的结果逐格一致。
mod common;
use common::{settle, streamer, Shown};
use mw_coord::Coord;
use mw_world::{BlockPos, FloodLight, LightEngine, Registry, World, AIR};
use mw_worldgen::Palette;

const START: BlockPos = BlockPos::new(8, 70, 8);

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn edited_light_equals_full_flood_for_every_thread_count() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let blocks = [palette.stone, AIR, palette.water, palette.dirt, AIR];
    for threads in [1, 2, 4] {
        let mut s = streamer(9, threads, 2, 2);
        let mut shown = Shown::default();
        settle(&mut s, START, &mut shown);
        let mut rng = 0x2545_F491_4F6C_DD1D_u64;
        for round in 0..4 {
            for _ in 0..16 {
                let r = next(&mut rng);
                let p = BlockPos::new(
                    START.x + (r % 40) as Coord - 20,
                    START.y + ((r >> 8) % 20) as Coord - 14,
                    START.z + ((r >> 16) % 40) as Coord - 20,
                );
                let id = blocks[(r >> 24) as usize % blocks.len()];
                s.world_mut().set_block_with(p, id, &reg);
            }
            settle(&mut s, START, &mut shown);
            let mut reference = World::new();
            let mut order: Vec<_> = s.world().loaded().collect();
            order.sort();
            for p in &order {
                reference.insert_chunk(*p, s.world().chunk(*p).unwrap().clone());
            }
            FloodLight.update(&mut reference, &reg);
            for p in order {
                assert!(
                    s.world().light_chunk(p) == reference.light_chunk(p),
                    "light differs at {p:?} (threads={threads}, round={round})"
                );
            }
        }
    }
}
