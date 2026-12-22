#![cfg(feature = "factory")]
//! 采石机：水车带动时往下挖天然地层，货进旁边的箱子；别人搭的方块原样留着。

mod power_support;

use mw_play::{Conduits, Containers, Industry, VoxelGame};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{game, Mem};

const AT: BlockPos = BlockPos::new(8, 20, 8);
const CHEST: BlockPos = BlockPos::new(9, 20, 8);
const WHEEL: BlockPos = BlockPos::new(8, 20, 9);

struct Fx {
    game: VoxelGame,
    world: World,
    ind: Industry,
    cond: Conduits,
    cont: Containers,
}

impl Fx {
    fn new(wheel: bool) -> Self {
        let game = game();
        let reg = game.registry();
        let ind = Industry::new(reg).unwrap();
        let cond = Conduits::new(reg);
        let cont = Containers::new(reg, 64);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 1, 0), Chunk::filled(AIR));
        world.drain_events();
        let mut fx = Self {
            game,
            world,
            ind,
            cond,
            cont,
        };
        // 第一层：一圈石头里夹一块木板和一块铜矿。
        for x in 6..=10 {
            for z in 6..=10 {
                fx.put(BlockPos::new(x, 19, z), "base:stone");
            }
        }
        fx.put(BlockPos::new(7, 19, 6), "base:planks");
        fx.put(BlockPos::new(6, 19, 6), "base:ore_copper");
        fx.put(AT, "base:quarry:west");
        fx.put(CHEST, "base:chest");
        if wheel {
            fx.put(WHEEL, "base:waterwheel_t1");
            for (x, y, z) in [(8, 21, 9), (7, 20, 9), (9, 20, 9), (8, 20, 10)] {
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

    fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.ind.tick(0.1);
            for (pos, id) in self.ind.dig_quarries(&self.world) {
                self.world.set_block(pos, id);
            }
            self.settle();
        }
    }

    fn count(&mut self, key: &str) -> u32 {
        let item = self.ind.items().id(key).unwrap().0;
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    fn is(&self, pos: BlockPos, name: &str) -> bool {
        self.world.block(pos) == self.game.registry().lookup(name)
    }
}

#[test]
fn a_driven_quarry_digs_ground_and_leaves_built_blocks() {
    let mut fx = Fx::new(true);
    fx.run(30);
    // 第一格是铜矿，2 秒挖一格。
    assert!(fx.world.block(BlockPos::new(6, 19, 6)) == Some(AIR));
    assert_eq!(fx.count("copper_ore"), 1);
    fx.run(600);
    assert_eq!(fx.count("cobble"), 23, "25 格里一块矿、一块木板");
    assert!(fx.is(BlockPos::new(7, 19, 6), "base:planks"));
}

#[test]
fn a_quarry_without_rotation_digs_nothing() {
    let mut fx = Fx::new(false);
    fx.run(100);
    assert!(fx.is(BlockPos::new(6, 19, 6), "base:ore_copper"));
}

#[test]
fn a_loaded_quarry_carries_on_where_it_stopped() {
    let mut fx = Fx::new(true);
    fx.run(70);
    let dug = fx.count("cobble") + fx.count("copper_ore");
    assert!(dug >= 2);
    let mut store = Mem::default();
    fx.ind.save_transit(&mut store).unwrap();
    let mut again = Industry::new(fx.game.registry()).unwrap();
    again.load_transit(&mut store).unwrap();
    fx.ind = again;
    // 重新给水车和两头接线。
    let events = [mw_world::WorldEvent::ChunkLoaded(ChunkPos::new(0, 1, 0))];
    fx.ind
        .apply_with_pipes(&fx.world, &mut fx.cond, &mut fx.cont, &events);
    fx.run(100);
    assert!(fx.count("cobble") + fx.count("copper_ore") > dug);
}
