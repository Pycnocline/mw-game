#![cfg(feature = "factory")]
//! 世界里的物品管把两台机器连起来，货物随工厂时钟搬运（设计：networks-from-blocks）。

use mw_logistics::Stack;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry, LabelerAction};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

struct Fx {
    reg: Registry,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
    dust: u32,
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

/// 两端各一个方块、中间 `pipes` 个物品管，沿 x 排开。
fn build(left: &str, pipes: i32, right: &str) -> Fx {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let cont = Containers::new(&reg, 64);
    let dust = ind.items().id("copper_dust").unwrap().0;
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut fx = Fx {
        reg,
        world,
        ind,
        cond,
        cont,
        dust,
    };
    fx.place(0, left);
    for x in 1..=pipes {
        fx.place(x, "base:pipe_t0");
    }
    fx.place(pipes + 1, right);
    fx.settle();
    fx
}

/// 一台机器、`pipes` 个物品管、另一台机器，沿 x 排开，源机器里有 8 个铜粉。
fn fixture(pipes: i32) -> Fx {
    let mut fx = build("base:crusher", pipes, "base:crusher");
    let dust = fx.dust;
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
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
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

fn chest_total(fx: &mut Fx, x: i32) -> u32 {
    fx.cont
        .chest_at(&fx.world, at(x))
        .map_or(0, |c| c.read().unwrap().total())
}

fn fill_chest(fx: &mut Fx, x: i32, n: u32) {
    let dust = fx.dust;
    let chest = fx.cont.chest_at(&fx.world, at(x)).unwrap();
    use mw_logistics::store::ItemStore;
    let accepted = chest.write().unwrap().give(Stack {
        item: dust,
        count: n,
    });
    assert_eq!(accepted, n);
}

#[test]
fn a_chest_feeds_a_machine_through_the_pipes() {
    let mut fx = build("base:chest", 3, "base:crusher");
    fill_chest(&mut fx, 0, 8);
    fx.settle();
    assert_eq!(fx.ind.pipes().run_count(), 1);
    fx.run(30);
    let dust = fx.dust;
    let got = fx.ind.with_machine(at(4), |m| m.input.count(dust)).unwrap();
    assert_eq!(
        (chest_total(&mut fx, 0), got, fx.ind.pipes().in_transit()),
        (0, 8, 0)
    );
}

#[test]
fn two_chests_go_from_the_smaller_coordinate_and_a_full_target_stops_the_flow() {
    let mut fx = build("base:chest", 2, "base:chest");
    fill_chest(&mut fx, 0, 20);
    fx.settle();
    fx.run(60);
    assert_eq!(
        chest_total(&mut fx, 0) + chest_total(&mut fx, 3) + fx.ind.pipes().in_transit(),
        20
    );
    assert_eq!(chest_total(&mut fx, 3), 20, "原样搬完");
    // 目标满了：货物停在管里，不消失。
    let mut fx = build("base:chest", 2, "base:chest");
    let dust = fx.dust;
    let full = fx.cont.chest_at(&fx.world, at(3)).unwrap();
    {
        use mw_logistics::store::ItemStore;
        for _ in 0..mw_play::CHEST_SLOTS {
            full.write().unwrap().give(Stack {
                item: dust,
                count: 64,
            });
        }
    }
    fill_chest(&mut fx, 0, 20);
    fx.settle();
    fx.run(60);
    assert_eq!(
        chest_total(&mut fx, 0) + chest_total(&mut fx, 3) + fx.ind.pipes().in_transit(),
        20 + 64 * mw_play::CHEST_SLOTS as u32
    );
    assert!(fx.ind.pipes().in_transit() > 0);
}

#[test]
fn breaking_the_source_chest_hands_back_everything() {
    let mut fx = build("base:chest", 3, "base:crusher");
    fill_chest(&mut fx, 0, 8);
    fx.settle();
    fx.run(2);
    let transit = fx.ind.pipes().in_transit();
    assert!(transit > 0);
    fx.world.set_block(at(0), AIR);
    let spilled = fx.settle();
    let dust = fx.dust;
    let got = fx.ind.with_machine(at(4), |m| m.input.count(dust)).unwrap();
    assert_eq!(fx.ind.pipes().run_count(), 0);
    assert_eq!(spilled + got, 8, "箱子里剩的和在途的都掉出来，一件不丢");
}

#[test]
fn an_arrow_sends_machine_output_into_the_chest() {
    let mut fx = build("base:crusher", 3, "base:chest");
    let dust = fx.dust;
    fx.ind
        .with_machine(at(0), |m| m.output.insert(dust, 6))
        .unwrap();
    // 没有箭头：箱子是源，机器是目标，机器的产出出不来。
    fx.run(20);
    assert_eq!(chest_total(&mut fx, 4), 0);
    assert!(fx.cond.set_arrow(&fx.world, at(2), at(3)));
    fx.settle();
    fx.run(40);
    assert_eq!(chest_total(&mut fx, 4), 6, "机器的产出流进了箱子");
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn an_arrow_is_dropped_with_its_pipe_and_conflicting_arrows_stop_the_run() {
    let mut fx = build("base:crusher", 3, "base:chest");
    assert!(fx.cond.set_arrow(&fx.world, at(1), at(2)));
    assert!(fx.cond.set_arrow(&fx.world, at(3), at(2)));
    fx.settle();
    assert_eq!(fx.ind.pipes().run_count(), 0, "两个箭头互相矛盾");
    let glass = fx.reg.lookup("base:glass").unwrap();
    fx.world.set_block(at(3), glass);
    fx.settle();
    assert!(fx.cond.arrows().get(at(3)).is_none());
    assert!(
        !fx.cond.set_arrow(&fx.world, at(9), at(10)),
        "不是管线不能设"
    );
}
