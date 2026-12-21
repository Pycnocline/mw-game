#![cfg(feature = "factory")]
//! 缓冲箱：放进去的货按档位的固定速率排给相邻的箱子，步长不同结果相同，收不下的留在缓冲箱里。

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn p(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 2)
}

struct Fx {
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
    dust: u32,
}

fn build(tier: u8) -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let cont = Containers::new(&reg, 64);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(
        p(2),
        reg.lookup(&format!("base:buffer_chest_t{tier}")).unwrap(),
    );
    world.set_block(p(3), reg.lookup("base:chest").unwrap());
    let dust = ind.items().id("copper_dust").unwrap().0;
    let mut fx = Fx {
        world,
        ind,
        cond,
        cont,
        dust,
    };
    let events = fx.world.drain_events();
    fx.cond.on_events(&fx.world, &events);
    fx.cont.on_events(&fx.world, &events);
    fx.ind
        .apply_with_pipes(&fx.world, &mut fx.cond, &mut fx.cont, &events);
    let b = fx.cont.chest_at(&fx.world, p(2)).unwrap();
    let put = b.write().unwrap().give(Stack {
        item: fx.dust,
        count: 40,
    });
    assert_eq!(put, 40);
    fx
}

impl Fx {
    fn count(&mut self, x: i32) -> u32 {
        let c = self.cont.chest_at(&self.world, p(x)).unwrap();
        let n = c.read().unwrap().count_of(self.dust);
        n
    }
}

#[test]
fn a_buffer_chest_releases_at_its_tier_rate_whatever_the_step() {
    for step in [0.05f32, 0.1, 0.5, 2.0] {
        let mut fx = build(0);
        for _ in 0..(4.0 / step).round() as u32 {
            fx.ind.tick(step);
        }
        // 0 档每秒 4 件：4 秒 16 件。
        assert_eq!(fx.count(3), 16, "步长 {step}");
        assert_eq!(fx.count(2), 24, "步长 {step}");
    }
}

#[test]
fn a_higher_tier_releases_faster() {
    let mut fx = build(3);
    for _ in 0..10 {
        fx.ind.tick(0.1);
    }
    // 3 档每秒 32 件：1 秒 32 件。
    assert_eq!(fx.count(3), 32);
    assert_eq!(fx.count(2), 8);
}

#[test]
fn what_the_neighbour_refuses_stays_in_the_buffer() {
    let mut fx = build(0);
    let c = fx.cont.chest_at(&fx.world, p(3)).unwrap();
    // 把邻箱塞满另一种货。
    let other = fx.ind.items().id("iron_dust").unwrap().0;
    for _ in 0..27 {
        c.write().unwrap().give(Stack {
            item: other,
            count: 64,
        });
    }
    for _ in 0..40 {
        fx.ind.tick(0.1);
    }
    assert_eq!(fx.count(3), 0);
    assert_eq!(fx.count(2), 40, "货一件不丢，都还在缓冲箱里");
}
