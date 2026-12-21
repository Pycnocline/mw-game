#![cfg(feature = "factory")]
//! 限量管与传输节点：右键逐档切换设置。

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

fn z(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 1, z)
}

/// 源箱 (0,1,1)、节点 (1,1,1)、管 (2,1,1)，目的地箱 (5,1,1)。
fn build() -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let cont = Containers::new(&reg, 64);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut fx = Fx {
        reg,
        world,
        ind,
        cond,
        cont,
    };
    for (pos, name) in [
        (z(0, 1), "base:chest"),
        (z(1, 1), "base:transfer_node"),
        (z(2, 1), "base:pipe_t0"),
        (z(5, 1), "base:chest"),
    ] {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(pos, id);
    }
    fx.settle();
    fx
}

impl Fx {
    fn settle(&mut self) {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        assert!(drops.is_empty());
    }
}

#[test]
fn right_clicking_a_limiter_or_a_node_cycles_through_its_settings() {
    let mut fx = build();
    let limiter = fx.reg.lookup("base:pipe_limiter").unwrap();
    fx.world.set_block(z(3, 1), limiter);
    fx.settle();
    assert!(fx.ind.usable(z(3, 1)) && fx.ind.usable(z(1, 1)));
    assert!(!fx.ind.usable(z(2, 1)), "普通管右键没有效果");
    let mut caps = Vec::new();
    for _ in 0..8 {
        assert!(fx.ind.use_block(z(3, 1)));
        assert!(fx.ind.take_notice().is_some());
        caps.push(fx.ind.pipe_limit(z(3, 1)));
    }
    assert_eq!(
        caps,
        [
            Some(1),
            Some(4),
            Some(8),
            Some(16),
            Some(32),
            Some(64),
            None,
            Some(1)
        ]
    );
    let mut kits = Vec::new();
    for _ in 0..5 {
        assert!(fx.ind.use_block(z(1, 1)));
        kits.push(fx.ind.pipes().node_kits(z(1, 1)));
    }
    assert_eq!(kits, [1, 2, 3, 0, 1]);
}
