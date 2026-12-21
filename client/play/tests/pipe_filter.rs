#![cfg(feature = "factory")]
//! 管线入口按物品过滤：入口拒收的物品不进管子，也就不会停在末端挡住后面的货。

use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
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

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

/// 箱子、三格管、粉碎机，沿 x 排开。
fn build() -> Fx {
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
    for (x, name) in [
        (0, "base:chest"),
        (1, "base:pipe_t0"),
        (2, "base:pipe_t0"),
        (3, "base:pipe_t0"),
        (4, "base:crusher"),
    ] {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(at(x), id);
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

    fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.ind.tick(0.1);
        }
    }

    fn give(&mut self, item: u32, count: u32) {
        let chest = self.cont.chest_at(&self.world, at(0)).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    fn chest_count(&mut self, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, at(0)).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }
}

#[test]
fn the_entry_only_takes_listed_items_and_the_rest_stays_in_the_chest() {
    let mut fx = build();
    let (dust, other) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.give(other, 5);
    fx.give(dust, 8);
    fx.ind.set_pipe_filter(at(2), &["copper_dust"]).unwrap();
    fx.settle();
    assert_eq!(fx.ind.pipe_filter(at(2)), ["copper_dust"]);
    fx.run(40);
    let got = fx.ind.with_machine(at(4), |m| m.input.count(dust)).unwrap();
    assert_eq!(got, 8, "名单里的货全部到达");
    assert_eq!(fx.chest_count(other), 5, "名单外的货原样留在箱子里");
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn clearing_the_filter_lets_everything_in_again_and_a_broken_pipe_forgets_it() {
    let mut fx = build();
    let (dust, other) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.give(other, 5);
    fx.ind.set_pipe_filter(at(1), &["copper_dust"]).unwrap();
    fx.settle();
    fx.run(20);
    assert_eq!(fx.chest_count(other), 5);
    fx.ind.set_pipe_filter(at(1), &[]).unwrap();
    fx.settle();
    fx.run(1);
    assert!(fx.chest_count(other) < 5, "不过滤时入口照常取货");
    fx.ind.set_pipe_filter(at(1), &["copper_dust"]).unwrap();
    fx.settle();
    fx.world.set_block(at(1), AIR);
    fx.settle();
    assert!(fx.ind.pipe_filter(at(1)).is_empty());
    let _ = dust;
}

#[test]
fn bad_filters_are_refused_and_change_nothing() {
    let mut fx = build();
    let dust = 0;
    use mw_play::FilterError;
    assert_eq!(
        fx.ind.set_pipe_filter(at(9), &["copper_dust"]),
        Err(FilterError::NotAPipe)
    );
    assert_eq!(
        fx.ind.set_pipe_filter(at(2), &["no_such_item"]),
        Err(FilterError::UnknownItem)
    );
    let keys: Vec<String> = (0..7)
        .map(|i| fx.ind.items().get(mw_items::ItemId(i)).key.clone())
        .collect();
    let names: Vec<&str> = keys.iter().map(String::as_str).collect();
    assert_eq!(
        fx.ind.set_pipe_filter(at(2), &names),
        Err(FilterError::TooLong)
    );
    assert!(fx.ind.pipe_filter(at(2)).is_empty());
    fx.ind.set_pipe_filter(at(2), &names[..6]).unwrap();
    assert_eq!(fx.ind.pipe_filter(at(2)).len(), 6);
    let _ = dust;
}

#[test]
fn filters_survive_a_save_and_load() {
    let mut a = build();
    a.ind
        .set_pipe_filter(at(2), &["copper_dust", "iron_dust"])
        .unwrap();
    let mut store = mw_runtime::MemoryStore::default();
    a.ind.save_transit(&mut store).unwrap();
    let mut b = build();
    b.ind.load_transit(&mut store).unwrap();
    assert_eq!(b.ind.pipe_filter(at(2)), ["copper_dust", "iron_dust"]);
}
