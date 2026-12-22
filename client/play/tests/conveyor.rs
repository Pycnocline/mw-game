#![cfg(feature = "factory")]
//! 传送带与机械臂：水车带动时把箱子里的矿石送进机器，存档后带上的货还在。

mod power_support;

use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_play::{Conduits, Containers, Industry, VoxelGame};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{at, game, Mem};

struct Fx {
    game: VoxelGame,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

const WHEEL: [(i32, i32, i32); 1] = [(2, 1, 2)];
const WATER: [(i32, i32, i32); 5] = [(2, 2, 2), (2, 0, 2), (1, 1, 2), (3, 1, 2), (2, 1, 3)];
/// 箱子、机械臂、两格传送带、机械臂、粉碎机，沿 x 排开，货往 +x 走。
const LINE: [(i32, &str); 6] = [
    (0, "base:chest"),
    (1, "base:robot_arm:west"),
    (2, "base:conveyor:west"),
    (3, "base:conveyor:west"),
    (4, "base:robot_arm:west"),
    (5, "base:crusher"),
];

impl Fx {
    fn new(wheel: bool) -> Self {
        let game = game();
        let reg = game.registry();
        let ind = Industry::new(reg).unwrap();
        let cond = Conduits::new(reg);
        let cont = Containers::new(reg, 64);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let mut fx = Self {
            game,
            world,
            ind,
            cond,
            cont,
        };
        for (x, name) in LINE {
            fx.put(at(x), name);
        }
        if wheel {
            for (x, y, z) in WHEEL {
                fx.put(BlockPos::new(x, y, z), "base:waterwheel_t1");
            }
            for (x, y, z) in WATER {
                fx.put(BlockPos::new(x, y, z), "base:water");
            }
        }
        assert!(fx.settle().is_empty());
        fx
    }

    fn put(&mut self, pos: BlockPos, name: &str) {
        let id = self
            .game
            .registry()
            .lookup(name)
            .unwrap_or_else(|| panic!("缺少 {name}"));
        self.world.set_block(pos, id);
    }

    fn settle(&mut self) -> Vec<(u32, u32)> {
        let events = self.world.drain_events();
        self.cond.on_events(&self.world, &events);
        let mut drops = self.cont.on_events(&self.world, &events);
        drops.extend(self.ind.apply_with_pipes(
            &self.world,
            &mut self.cond,
            &mut self.cont,
            &events,
        ));
        drops.into_iter().flat_map(|d| d.items).collect()
    }

    fn ore(&self) -> u32 {
        self.ind.items().id("copper_ore").unwrap().0
    }

    fn fill(&mut self, count: u32) {
        let item = self.ore();
        let chest = self.cont.chest_at(&self.world, at(0)).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    /// 箱子里、带上爪里、机器进料口的矿石数。
    fn counts(&mut self) -> (u32, u32, u32) {
        let ore = self.ore();
        let chest = self.cont.chest_at(&self.world, at(0)).unwrap();
        let held = chest.read().unwrap().count_of(ore);
        let riding = self.ind.pipe_cargo().len() as u32;
        let fed = self
            .ind
            .read_machine(at(5), |m| m.input.count(ore))
            .unwrap_or(0);
        (held, riding, fed)
    }

    fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.ind.tick(0.1);
        }
    }
}

#[test]
fn a_driven_line_carries_ore_into_a_machine() {
    let mut fx = Fx::new(true);
    fx.fill(4);
    fx.run(12);
    let (held, riding, fed) = fx.counts();
    assert!(riding > 0, "带上看得见货：{held} {riding} {fed}");
    assert_eq!(held + riding + fed, 4, "一件货只在一处");
    fx.run(200);
    assert_eq!(fx.counts(), (0, 0, 4));
}

#[test]
fn nothing_moves_without_rotation() {
    let mut fx = Fx::new(false);
    fx.fill(4);
    fx.run(100);
    assert_eq!(fx.counts(), (4, 0, 0));
}

#[test]
fn cargo_survives_a_save_and_falls_out_when_the_belt_is_broken() {
    let mut fx = Fx::new(true);
    fx.fill(4);
    fx.run(20);
    let before = fx.ind.pipe_cargo();
    assert!(!before.is_empty());
    let mut store = Mem::default();
    fx.ind.save_transit(&mut store).unwrap();
    let mut again = Industry::new(fx.game.registry()).unwrap();
    again.load_transit(&mut store).unwrap();
    assert_eq!(again.pipe_cargo().len(), before.len());

    let riding = before.len();
    for x in 1..=4 {
        fx.world.set_block(at(x), AIR);
    }
    assert_eq!(fx.settle().len(), riding);
}

#[test]
fn slicing_time_differently_gives_the_same_line() {
    let (mut a, mut b) = (Fx::new(true), Fx::new(true));
    a.fill(8);
    b.fill(8);
    a.run(40);
    for _ in 0..4 {
        b.ind.tick(1.0);
    }
    assert_eq!(a.counts(), b.counts());
    assert_eq!(a.ind.pipe_cargo(), b.ind.pipe_cargo());
}
