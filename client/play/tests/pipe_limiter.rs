#![cfg(feature = "factory")]
//! 过滤管与限量管：过滤管最多放 9 项，限量管让末端容器每种物品不超过上限，超出的货留在源箱。

use mw_content::logistics_blocks::register_logistics_blocks;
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

/// 箱子、过滤管、限量管、普通管、粉碎机，沿 x 排开。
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
    for (x, name) in [
        (0, "base:chest"),
        (1, "base:pipe_filter"),
        (2, "base:pipe_limiter"),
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
fn the_limiter_keeps_the_far_end_at_its_cap_and_the_rest_stays_in_the_chest() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 8);
    fx.ind.set_pipe_limit(at(2), 3).unwrap();
    fx.settle();
    fx.run(40);
    let got = fx.ind.with_machine(at(4), |m| m.input.count(dust)).unwrap();
    assert_eq!(got, 3, "末端只收到上限");
    assert_eq!(fx.chest_count(dust), 5, "多的货留在箱子里，没有丢");
    assert_eq!(fx.ind.pipes().in_transit(), 0);
    fx.ind.set_pipe_limit(at(2), 6).unwrap();
    fx.settle();
    fx.run(40);
    let got = fx.ind.with_machine(at(4), |m| m.input.count(dust)).unwrap();
    assert_eq!(got, 6, "调高上限后继续送");
    fx.ind.set_pipe_limit(at(2), 0).unwrap();
    fx.settle();
    fx.run(40);
    assert_eq!(fx.chest_count(dust), 0, "清除上限后全部送完");
}

#[test]
fn an_item_at_its_cap_does_not_block_other_items() {
    let mut fx = build();
    let (dust, other) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.give(dust, 4);
    fx.give(other, 4);
    fx.ind.set_pipe_limit(at(2), 2).unwrap();
    fx.settle();
    fx.run(60);
    let (a, b) = fx
        .ind
        .with_machine(at(4), |m| (m.input.count(dust), m.input.count(other)))
        .unwrap();
    assert_eq!((a, b), (2, 2), "两种物品各自按上限送达");
    assert_eq!(fx.chest_count(dust) + fx.chest_count(other), 4);
}

#[test]
fn only_a_limiter_takes_a_limit_and_only_a_filter_pipe_takes_nine_items() {
    let mut fx = build();
    use mw_play::FilterError;
    assert_eq!(fx.ind.set_pipe_limit(at(3), 5), Err(FilterError::NotAPipe));
    assert_eq!(fx.ind.set_pipe_limit(at(1), 5), Err(FilterError::NotAPipe));
    let keys: Vec<String> = (0..10)
        .map(|i| fx.ind.items().get(mw_items::ItemId(i)).key.clone())
        .collect();
    let names: Vec<&str> = keys.iter().map(String::as_str).collect();
    assert_eq!(
        fx.ind.set_pipe_filter(at(1), &names),
        Err(FilterError::TooLong)
    );
    fx.ind.set_pipe_filter(at(1), &names[..9]).unwrap();
    assert_eq!(fx.ind.pipe_filter(at(1)).len(), 9);
    assert_eq!(
        fx.ind.set_pipe_filter(at(3), &names[..7]),
        Err(FilterError::TooLong),
        "普通管仍是 6 项"
    );
}

#[test]
fn the_filter_pipe_passes_only_listed_items() {
    let mut fx = build();
    let (dust, other) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.give(dust, 3);
    fx.give(other, 3);
    fx.ind.set_pipe_filter(at(1), &["copper_dust"]).unwrap();
    fx.settle();
    fx.run(40);
    let got = fx.ind.with_machine(at(4), |m| m.input.count(dust)).unwrap();
    assert_eq!(got, 3);
    assert_eq!(fx.chest_count(other), 3, "名单外的货留在箱子里");
}

#[test]
fn limits_survive_a_save_and_load_and_a_broken_limiter_forgets_its_cap() {
    let mut a = build();
    a.ind.set_pipe_limit(at(2), 7).unwrap();
    let mut store = mw_runtime::MemoryStore::default();
    a.ind.save_transit(&mut store).unwrap();
    let mut b = build();
    b.ind.load_transit(&mut store).unwrap();
    assert_eq!(b.ind.pipe_limit(at(2)), Some(7));
    b.world.set_block(at(2), AIR);
    b.settle();
    assert_eq!(b.ind.pipe_limit(at(2)), None);
}
