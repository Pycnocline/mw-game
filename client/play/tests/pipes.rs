//! 世界里的物品管把两台机器连起来，货物随工厂时钟搬运（设计：networks-from-blocks）。

use mw_play::{Conduits, Industry, LabelerAction};
use mw_world::{
    register_machine_blocks, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    dust: u32,
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

/// 一台机器、`pipes` 个物品管、另一台机器，沿 x 排开，源机器里有 8 个铜粉。
fn fixture(pipes: i32) -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let dust = ind.items().id("copper_dust").unwrap().0;
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut fx = Fx {
        reg,
        world,
        ind,
        cond,
        dust,
    };
    fx.place(0, "base:crusher");
    for x in 1..=pipes {
        fx.place(x, "base:pipe_t0");
    }
    fx.place(pipes + 1, "base:crusher");
    fx.settle();
    fx.ind
        .with_machine(at(0), |m| m.output.insert(dust, 8))
        .unwrap();
    fx
}

impl Fx {
    fn place(&mut self, x: i32, name: &str) {
        let id = self.reg.lookup(name).unwrap();
        self.world.set_block(at(x), id);
    }

    /// 处理世界事件；返回退不回源机器的货物数。
    fn settle(&mut self) -> u32 {
        let events = self.world.drain_events();
        let drops = self
            .ind
            .apply_with_pipes(&self.world, &mut self.cond, &events);
        drops.iter().flat_map(|d| &d.items).map(|i| i.1).sum()
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.ind.tick(&self.world, 0.1);
        }
    }

    /// 源输出、目标输入、在途货物。
    fn stock(&mut self, last: i32) -> (u32, u32, u32) {
        let d = self.dust;
        let src = self
            .ind
            .with_machine(at(0), |m| m.output.count(d) + m.input.count(d))
            .unwrap();
        let dst = self
            .ind
            .with_machine(at(last), |m| m.input.count(d))
            .unwrap();
        (src, dst, self.ind.pipes().in_transit())
    }
}

#[test]
fn cargo_moves_between_two_machines_and_nothing_is_lost() {
    let mut fx = fixture(3);
    assert_eq!(fx.settle(), 0);
    assert_eq!(fx.ind.pipes().run_count(), 1);
    fx.run(2);
    let (src, dst, transit) = fx.stock(4);
    assert_eq!(dst, 0, "三段还没走完");
    assert_eq!(src + transit, 8);
    fx.run(20);
    let (src, dst, transit) = fx.stock(4);
    assert_eq!((src, dst, transit), (0, 8, 0));
}

#[test]
fn breaking_a_pipe_sends_cargo_back_to_the_source() {
    let mut fx = fixture(3);
    fx.settle();
    fx.run(2);
    assert!(fx.stock(4).2 > 0, "路上有货");
    fx.world.set_block(at(2), AIR);
    let spilled = fx.settle();
    let (src, dst, transit) = fx.stock(4);
    assert_eq!(fx.ind.pipes().run_count(), 0);
    assert_eq!(transit, 0);
    assert_eq!(src + dst + spilled, 8);
}

#[test]
fn a_branch_stops_the_run_without_losing_cargo() {
    let mut fx = fixture(3);
    fx.settle();
    fx.run(2);
    let side = fx.reg.lookup("base:pipe_t0").unwrap();
    fx.world.set_block(BlockPos::new(2, 2, 1), side);
    fx.world.set_block(BlockPos::new(2, 0, 1), side);
    let spilled = fx.settle();
    let (src, dst, transit) = fx.stock(4);
    assert_eq!(fx.ind.pipes().run_count(), 0);
    assert_eq!(src + dst + transit + spilled, 8);
}

#[test]
fn a_different_tag_cuts_the_run() {
    let mut fx = fixture(3);
    fx.settle();
    assert_eq!(fx.ind.pipes().run_count(), 1);
    let n = fx.cond.label(&fx.world, &LabelerAction::Cell(at(2)), 5);
    assert_eq!(n, 1);
    fx.settle();
    assert_eq!(fx.ind.pipes().run_count(), 0);
    fx.run(30);
    let (src, dst, transit) = fx.stock(4);
    assert_eq!((src, dst, transit), (8, 0, 0), "没有路，货不动");
}

#[test]
fn an_unchanged_run_is_kept_while_the_world_changes_elsewhere() {
    let mut fx = fixture(3);
    fx.settle();
    fx.run(2);
    let before = fx.stock(4);
    let glass = fx.reg.lookup("base:glass").unwrap();
    fx.world.set_block(at(9), glass);
    fx.settle();
    assert_eq!(fx.stock(4), before, "在途货物没动");
    assert_eq!(fx.ind.pipes().run_count(), 1);
}
