#![cfg(feature = "factory")]
//! 分叉管网里的过滤管、限量管和抽取管：过滤管挡在根段入口，限量管卡住自己所在的出口，
//! 抽取管靠手摇柄和发条盒驱动；换了一个出口货物就改走另一个，一件不丢。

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

const CHEST: BlockPos = BlockPos::new(0, 1, 1);
const ROOT: BlockPos = BlockPos::new(1, 1, 1);
const FORK: BlockPos = BlockPos::new(2, 1, 1);
const TO_A: BlockPos = BlockPos::new(3, 1, 1);
const A: BlockPos = BlockPos::new(4, 1, 1);
const B: BlockPos = BlockPos::new(2, 1, 3);
const ABOVE_ROOT: BlockPos = BlockPos::new(1, 2, 1);

/// 箱子 → 根段管 `root` → 岔口 → 通 A 的管 `to_a` → 粉碎机 A；岔口另一边 → 管 → 粉碎机 B。
fn build(root: &str, to_a: &str) -> Fx {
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
    let cells = [
        (CHEST, "base:chest"),
        (ROOT, root),
        (FORK, "base:pipe_t0"),
        (TO_A, to_a),
        (A, "base:crusher"),
        (BlockPos::new(2, 1, 2), "base:pipe_t0"),
        (B, "base:crusher"),
    ];
    for (p, name) in cells {
        let id = fx.reg.lookup(name).unwrap();
        fx.world.set_block(p, id);
    }
    fx.settle();
    assert_eq!(fx.ind.pipes().tree_count(), 1, "岔口管网建成一棵树");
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

    fn place(&mut self, pos: BlockPos, name: &str) {
        let id = self.reg.lookup(name).unwrap();
        self.world.set_block(pos, id);
        self.settle();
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
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
    }

    fn chest_count(&mut self, item: u32) -> u32 {
        let chest = self.cont.chest_at(&self.world, CHEST).unwrap();
        let n = chest.read().unwrap().count_of(item);
        n
    }

    fn got(&mut self, at: BlockPos, item: u32) -> u32 {
        self.ind
            .with_machine(at, |mach| mach.input.count(item))
            .unwrap()
    }
}

#[test]
fn a_filter_pipe_at_the_root_keeps_other_items_in_the_chest() {
    let mut fx = build("base:pipe_filter", "base:pipe_t0");
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.ind.set_pipe_filter(ROOT, &["copper_dust"]).unwrap();
    fx.settle();
    fx.give(copper, 8);
    fx.give(iron, 8);
    fx.run(40);
    assert_eq!(fx.got(A, copper) + fx.got(B, copper), 8, "铜粉全部送到");
    assert_eq!(fx.chest_count(iron), 8, "铁粉一件没进管");
    assert_eq!(fx.got(A, iron) + fx.got(B, iron), 0);
    fx.ind.set_pipe_filter(ROOT, &[]).unwrap();
    fx.settle();
    fx.run(40);
    assert_eq!(fx.got(A, iron) + fx.got(B, iron), 8, "清掉名单后铁粉也走");
}

#[test]
fn a_limiter_on_one_exit_sends_the_rest_to_the_other() {
    // 通 A 的管是限量管，上限 4：A 只收 4 件，其余 8 件全部改走 B。
    let mut fx = build("base:pipe_t0", "base:pipe_limiter");
    let dust = fx.id("copper_dust");
    fx.ind.set_pipe_limit(TO_A, 4).unwrap();
    fx.settle();
    fx.give(dust, 12);
    fx.run(60);
    assert_eq!((fx.got(A, dust), fx.got(B, dust)), (4, 8));
    assert_eq!(fx.chest_count(dust) + fx.ind.pipes().in_transit(), 0);
}

#[test]
fn clearing_the_limit_lets_the_exit_take_packets_again() {
    let mut fx = build("base:pipe_t0", "base:pipe_limiter");
    let dust = fx.id("copper_dust");
    fx.ind.set_pipe_limit(TO_A, 4).unwrap();
    fx.settle();
    fx.give(dust, 12);
    fx.run(60);
    assert_eq!((fx.got(A, dust), fx.got(B, dust)), (4, 8));
    fx.ind.set_pipe_limit(TO_A, 0).unwrap();
    fx.settle();
    fx.give(dust, 8);
    fx.run(60);
    assert_eq!(fx.got(A, dust) + fx.got(B, dust), 20, "一件不少");
    assert!(fx.got(A, dust) > 4, "名额放开后 A 又收货");
}

#[test]
fn an_extractor_root_only_moves_when_driven() {
    let mut fx = build("base:pipe_extractor", "base:pipe_t0");
    let dust = fx.id("copper_dust");
    fx.give(dust, 20);
    fx.run(30);
    assert_eq!(fx.chest_count(dust), 20, "没有驱动件不抽");
    fx.place(ABOVE_ROOT, "base:hand_crank");
    assert!(fx.ind.use_block(ABOVE_ROOT));
    assert!(
        !fx.ind.use_block(ABOVE_ROOT),
        "入口还占着，同一刻再摇不出货"
    );
    fx.run(10);
    assert_eq!(fx.got(A, dust) + fx.got(B, dust), 4, "只发出首包");
    for _ in 0..2 {
        assert!(fx.ind.use_block(ABOVE_ROOT));
        fx.run(1);
    }
    fx.run(10);
    assert_eq!(
        fx.got(A, dust) + fx.got(B, dust),
        12,
        "之后每秒摇一次各发一包"
    );
    assert_eq!(fx.chest_count(dust), 8);
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn a_clockwork_box_pulls_packets_and_the_extractor_filter_applies() {
    // 名单只放铜粉：发条盒带着抽取管只抽铜粉，铁粉原地不动。
    let mut fx = build("base:pipe_extractor", "base:pipe_t0");
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.ind.set_pipe_filter(ROOT, &["copper_dust"]).unwrap();
    fx.place(ABOVE_ROOT, "base:clockwork_box");
    fx.give(iron, 8);
    fx.give(copper, 12);
    fx.run(5);
    assert_eq!(fx.got(A, copper) + fx.got(B, copper), 0, "没上发条不动");
    assert!(fx.ind.use_block(ABOVE_ROOT));
    assert!(!fx.ind.use_block(ABOVE_ROOT), "已满 20 圈，再上没有效果");
    fx.run(40);
    assert_eq!(fx.got(A, copper) + fx.got(B, copper), 12);
    assert_eq!(fx.chest_count(iron), 8, "铁粉没被抽");
}

#[test]
fn the_tree_drive_state_is_saved_and_read_back() {
    let mut a = build("base:pipe_extractor", "base:pipe_t0");
    let dust = a.id("copper_dust");
    a.give(dust, 40);
    a.place(ABOVE_ROOT, "base:clockwork_box");
    assert!(a.ind.use_block(ABOVE_ROOT));
    a.run(3);
    let mut store = mw_runtime::MemoryStore::default();
    a.ind.save_transit(&mut store).unwrap();
    let mut b = build("base:pipe_extractor", "base:pipe_t0");
    b.place(ABOVE_ROOT, "base:clockwork_box");
    b.ind.load_transit(&mut store).unwrap();
    assert_eq!(
        a.ind.pipes().save_drives(),
        b.ind.pipes().save_drives(),
        "发条圈数和下次脉冲时间原样读回"
    );
}

#[test]
fn a_filter_pipe_on_a_branch_acts_as_that_exits_sorter_condition() {
    // 通 A 的管是过滤管，名单 {铜粉}：铜粉只去 A，铁粉没有出口列着它，走名单为空的 B。
    let mut fx = build("base:pipe_t0", "base:pipe_filter");
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.ind.set_pipe_filter(TO_A, &["copper_dust"]).unwrap();
    fx.settle();
    fx.give(copper, 8);
    fx.give(iron, 8);
    fx.run(60);
    assert_eq!((fx.got(A, copper), fx.got(B, copper)), (8, 0));
    assert_eq!((fx.got(A, iron), fx.got(B, iron)), (0, 8));
}

#[test]
fn a_branch_filter_and_a_sorter_list_are_intersected() {
    // A 出口：分拣名单 {铁粉}，过滤管名单 {铜粉}，交集为空，出口关闭；全部走 B。
    let mut fx = build("base:pipe_t0", "base:pipe_filter");
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    fx.ind.set_pipe_filter(TO_A, &["copper_dust"]).unwrap();
    fx.ind.configure(FORK, "list:1:iron_dust").unwrap();
    fx.settle();
    fx.give(copper, 4);
    fx.give(iron, 4);
    fx.run(60);
    assert_eq!(fx.got(A, copper) + fx.got(A, iron), 0, "A 出口关闭");
    assert_eq!(fx.got(B, copper) + fx.got(B, iron), 8, "货全走 B，一件不丢");
    // 名单放宽成 {铜粉, 铁粉}：交集是铁粉，铁粉去 A。
    fx.ind
        .set_pipe_filter(TO_A, &["copper_dust", "iron_dust"])
        .unwrap();
    fx.settle();
    fx.give(iron, 4);
    fx.run(60);
    assert_eq!(fx.got(A, iron), 4);
}
