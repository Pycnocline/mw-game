#![cfg(feature = "factory")]
//! 世界里的流体管把两个储罐连起来，液体随工厂时钟流动，重建时不丢。

use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const WATER: u32 = 1;

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

/// 储罐、`pipes` 个 0 档流体管、储罐，沿 x 排开。
fn build(pipes: i32) -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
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
    fx.place(0, "base:tank");
    for x in 1..=pipes {
        fx.place(x, "base:fluid_pipe_t0");
    }
    fx.place(pipes + 1, "base:tank");
    fx.settle();
    fx
}

impl Fx {
    fn place(&mut self, x: i32, name: &str) {
        let id = self.reg.lookup(name).unwrap();
        self.world.set_block(at(x), id);
    }

    /// 处理世界事件；返回退不回源端的液体毫升数。
    fn settle(&mut self) -> u32 {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        drops.iter().flat_map(|d| &d.fluids).map(|f| f.1).sum()
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.ind.tick(&self.world, 0.1);
        }
    }

    fn amount(&mut self, x: i32) -> u32 {
        self.cont
            .tanks()
            .tank_at(&self.world, at(x))
            .map_or(0, |t| t.read().unwrap().amount())
    }

    fn pour(&mut self, x: i32, ml: u32) {
        let t = self.cont.tanks().tank_at(&self.world, at(x)).unwrap();
        assert_eq!(t.write().unwrap().fill(WATER, ml).unwrap(), ml);
    }
}

#[test]
fn a_tank_feeds_another_through_the_fluid_pipes_and_nothing_is_lost() {
    let mut fx = build(3);
    fx.pour(0, 6_000);
    fx.settle();
    assert_eq!(fx.ind.fluid_pipes().run_count(), 1);
    fx.run(2);
    let (a, b, t) = (
        fx.amount(0),
        fx.amount(4),
        fx.ind.fluid_pipes().in_transit(),
    );
    assert_eq!(a + b + t, 6_000, "总量不变");
    assert!(b < 6_000, "还没流完");
    fx.run(30);
    assert_eq!((fx.amount(0), fx.amount(4)), (0, 6_000));
    assert_eq!(fx.ind.fluid_pipes().in_transit(), 0);
}

#[test]
fn breaking_a_pipe_sends_the_liquid_back_to_the_source() {
    let mut fx = build(3);
    fx.pour(0, 6_000);
    fx.settle();
    fx.run(2);
    let glass = fx.reg.lookup("base:glass").unwrap();
    fx.world.set_block(at(2), glass);
    assert_eq!(fx.settle(), 0, "放得下，不掉");
    assert_eq!(fx.ind.fluid_pipes().run_count(), 0);
    assert_eq!(fx.amount(0) + fx.amount(4), 6_000, "在途的退回了源罐");
    assert_eq!(fx.ind.fluid_pipes().in_transit(), 0);
}

#[test]
fn breaking_the_source_tank_spills_what_was_in_the_pipes_too() {
    let mut fx = build(3);
    fx.pour(0, 6_000);
    fx.settle();
    fx.run(2);
    let in_pipes = fx.ind.fluid_pipes().in_transit();
    assert!(in_pipes > 0);
    let air = AIR;
    fx.world.set_block(at(0), air);
    let spilled = fx.settle();
    assert_eq!(
        spilled + fx.amount(4),
        6_000,
        "罐里的和管里的都掉出来或到了对面"
    );
}

#[test]
fn an_arrow_runs_the_liquid_the_other_way() {
    let mut fx = build(3);
    fx.pour(4, 3_000);
    fx.settle();
    // 两端都是储罐，默认从坐标小的一端流到大的一端：源罐是空的，4 号罐里的不动。
    fx.run(30);
    assert_eq!((fx.amount(0), fx.amount(4)), (0, 3_000));
    // 箭头朝 x 小的方向，源变成 4 号罐，液体流到 0 号罐。
    assert!(fx.cond.set_arrow(&fx.world, at(2), at(1)));
    fx.settle();
    fx.run(30);
    assert_eq!((fx.amount(0), fx.amount(4)), (3_000, 0));
}
