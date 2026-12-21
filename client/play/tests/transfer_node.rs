#![cfg(feature = "factory")]
//! 传输节点：贴在箱子上，每个间隔抽一包，按搜索顺序轮流投递；筛管和限量管限制去向。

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

fn z(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 1, z)
}

/// 源箱 (0,1,1)、节点 (1,1,1)、管 x=2..4，目的地箱 D1 (2,1,0)、D2 (3,1,0)、D3 (5,1,1)。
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
        (z(3, 1), "base:pipe_t0"),
        (z(4, 1), "base:pipe_t0"),
        (z(2, 0), "base:chest"),
        (z(3, 0), "base:chest"),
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

    fn id(&self, key: &str) -> u32 {
        self.ind.items().id(key).unwrap().0
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * 10.0) as u32 {
            self.ind.tick(0.1);
        }
    }

    fn give(&mut self, item: u32, count: u32) {
        let chest = self.cont.chest_at(&self.world, z(0, 1)).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    fn count(&mut self, pos: BlockPos, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, pos).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    fn at_dests(&mut self, item: u32) -> [u32; 3] {
        [
            self.count(z(2, 0), item),
            self.count(z(3, 0), item),
            self.count(z(5, 1), item),
        ]
    }
}

#[test]
fn the_node_lists_destinations_nearest_first_and_hands_packets_out_in_turn() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    let (list, _) = fx.ind.pipes().node_report(z(1, 1)).unwrap();
    assert_eq!(list, [z(2, 0), z(3, 0), z(5, 1)]);
    fx.give(dust, 24);
    fx.run(3.5);
    assert_eq!(
        fx.at_dests(dust),
        [4, 0, 0],
        "前三秒各抽一包，只有最近的一包走完了"
    );
    assert_eq!(fx.ind.pipes().in_transit(), 8, "另两包还在管里");
    fx.run(6.5);
    assert_eq!(fx.at_dests(dust), [8, 8, 8], "指针回到第一个继续轮");
    assert_eq!(fx.count(z(0, 1), dust), 0);
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn a_full_or_capped_destination_is_skipped_and_nothing_is_lost() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    let limiter = fx.reg.lookup("base:pipe_limiter").unwrap();
    fx.world.set_block(z(3, 1), limiter);
    fx.settle();
    fx.ind.set_pipe_limit(z(3, 1), 2).unwrap();
    fx.settle();
    fx.give(dust, 40);
    fx.run(30.0);
    let [d1, d2, d3] = fx.at_dests(dust);
    assert_eq!((d2, d3), (2, 2), "限量管后面的两个目的地各只收 2 件");
    assert_eq!(d1 + d2 + d3 + fx.count(z(0, 1), dust), 40, "货没有丢");
}

#[test]
fn a_filter_pipe_hides_the_destinations_behind_it_from_other_items() {
    let mut fx = build();
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    let filter = fx.reg.lookup("base:pipe_filter").unwrap();
    fx.world.set_block(z(3, 1), filter);
    fx.settle();
    fx.ind.set_pipe_filter(z(3, 1), &["copper_dust"]).unwrap();
    fx.settle();
    fx.give(iron, 8);
    fx.give(copper, 8);
    fx.run(30.0);
    let [i1, i2, i3] = fx.at_dests(iron);
    assert_eq!((i2, i3), (0, 0), "铁粉只会去筛管前面的 D1");
    assert_eq!(i1, 8);
    assert_eq!(fx.at_dests(copper).iter().sum::<u32>(), 8);
}

#[test]
fn boost_kits_shorten_the_interval_and_survive_a_save() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 200);
    fx.ind.pipes.set_node_kits(z(1, 1), 3).unwrap();
    assert!(fx.ind.pipes.set_node_kits(z(1, 1), 4).is_err());
    assert!(
        fx.ind.pipes.set_node_kits(z(2, 1), 1).is_err(),
        "管不是节点"
    );
    fx.settle();
    fx.run(4.0);
    let moved: u32 = fx.at_dests(dust).iter().sum();
    assert_eq!(
        moved + fx.ind.pipes().in_transit(),
        16 * 4,
        "250 毫秒一包，4 秒 16 包，不是落地就是在路上"
    );
    let mut store = mw_runtime::MemoryStore::default();
    fx.ind.save_transit(&mut store).unwrap();
    let mut b = build();
    b.ind.load_transit(&mut store).unwrap();
    assert_eq!(b.ind.pipes().node_kits(z(1, 1)), 3);
}

#[test]
fn a_node_with_no_chest_beside_it_does_nothing() {
    let mut fx = build();
    fx.world.set_block(z(0, 1), AIR);
    fx.settle();
    assert!(fx.ind.pipes().node_report(z(1, 1)).is_none());
}

#[test]
fn slicing_time_differently_gives_the_same_deliveries_and_the_pointer_is_saved() {
    let mut a = build();
    let mut b = build();
    let dust = a.id("copper_dust");
    a.give(dust, 40);
    b.give(dust, 40);
    for _ in 0..70 {
        a.ind.tick(0.1);
    }
    for _ in 0..14 {
        b.ind.tick(0.5);
    }
    assert_eq!(a.at_dests(dust), b.at_dests(dust));
    assert_eq!(a.count(z(0, 1), dust), b.count(z(0, 1), dust));
    let mut store = mw_runtime::MemoryStore::default();
    a.ind.save_transit(&mut store).unwrap();
    let mut c = build();
    c.ind.load_transit(&mut store).unwrap();
    c.settle();
    assert_eq!(a.ind.pipes().save_nodes(), c.ind.pipes().save_nodes());
}

#[test]
fn settings_go_through_the_one_configure_entry_and_read_back() {
    let mut fx = build();
    let limiter = fx.reg.lookup("base:pipe_limiter").unwrap();
    fx.world.set_block(z(3, 1), limiter);
    fx.settle();
    assert!(fx.ind.configurable(z(1, 1), "node:2"));
    assert!(!fx.ind.configurable(z(1, 1), "node:4"), "最多 3 个提速件");
    assert!(!fx.ind.configurable(z(2, 1), "node:1"), "普通管不是节点");
    assert!(fx.ind.configurable(z(3, 1), "limit:5"));
    assert!(!fx.ind.configurable(z(2, 1), "limit:5"), "普通管不是限量管");
    fx.ind.configure(z(1, 1), "node:2").unwrap();
    fx.ind.configure(z(3, 1), "limit:5").unwrap();
    assert!(fx.ind.configure(z(2, 1), "limit:5").is_err());
    assert!(fx.ind.config_of(z(1, 1)).contains(&"node:2".to_owned()));
    assert!(fx.ind.config_of(z(3, 1)).contains(&"limit:5".to_owned()));
    fx.ind.configure(z(3, 1), "limit:0").unwrap();
    assert_eq!(fx.ind.pipe_limit(z(3, 1)), None);
}

#[test]
fn cargo_walks_the_pipe_and_can_be_seen_on_the_way() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 4);
    fx.run(1.5);
    let cargo = fx.ind.pipes().node_cargo(1_500);
    assert_eq!(cargo.len(), 1, "一包在途");
    assert_eq!((cargo[0].node, cargo[0].at), (z(1, 1), z(2, 1)));
    assert_eq!(cargo[0].permille, 500, "走到这格一半");
    assert_eq!(fx.at_dests(dust), [0, 0, 0], "还没到");
    fx.run(0.6);
    assert_eq!(fx.at_dests(dust), [4, 0, 0]);
    assert!(fx.ind.pipes().node_cargo(2_100).is_empty());
}

#[test]
fn boost_kits_also_make_the_cargo_travel_faster() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 4);
    fx.ind.pipes.set_node_kits(z(1, 1), 3).unwrap();
    fx.settle();
    fx.run(0.45);
    assert_eq!(
        fx.at_dests(dust),
        [0, 0, 0],
        "250 毫秒抽出，250 毫秒走完，还差一点"
    );
    assert_eq!(fx.ind.pipes().in_transit(), 4);
    fx.run(0.1);
    assert_eq!(fx.at_dests(dust), [4, 0, 0]);
}

#[test]
fn cargo_in_the_pipe_survives_a_save_and_is_delivered_once() {
    let mut a = build();
    let dust = a.id("copper_dust");
    a.give(dust, 4);
    a.run(1.5);
    let mut store = mw_runtime::MemoryStore::default();
    a.ind.save_transit(&mut store).unwrap();
    let mut b = build();
    b.give(dust, 4);
    let src = b.cont.chest_at(&b.world, z(0, 1)).unwrap();
    src.write().unwrap().take(4, &|_| true);
    b.ind.load_transit(&mut store).unwrap();
    b.settle();
    assert_eq!(b.ind.pipes().in_transit(), 4, "在途货物读回");
    b.run(3.0);
    assert_eq!(b.at_dests(dust).iter().sum::<u32>(), 4);
    assert_eq!(b.count(z(0, 1), dust), 0);
    assert_eq!(b.ind.pipes().in_transit(), 0);
}

#[test]
fn a_destination_removed_mid_flight_sends_the_cargo_back_not_into_thin_air() {
    let mut fx = build();
    let dust = fx.id("copper_dust");
    fx.give(dust, 4);
    fx.run(1.5);
    fx.world.set_block(z(2, 0), AIR);
    fx.settle();
    fx.run(5.0);
    let total = fx.count(z(3, 0), dust) + fx.count(z(5, 1), dust);
    let all = total + fx.count(z(0, 1), dust) + fx.ind.pipes().in_transit();
    assert_eq!(all, 4);
}
