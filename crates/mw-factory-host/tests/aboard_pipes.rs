//! 管线跟着载具搬家：货、过滤名单、分拣出口和流向都照原样，转过方向也一样，一件不多一件不少。

use mw_factory_host::{FactoryState, Haul};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::Containers;
use mw_world::{
    BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR,
};
use std::collections::BTreeMap;

/// 地上和车上的原点。车上那处地形永远不会载入。
const GROUND: BlockPos = BlockPos::new(8, 4, 8);
const DECK: BlockPos = BlockPos::new(8, 1 << 30, 8);
/// 停回地上时换一处，免得和原来的混淆。
const LATER: BlockPos = BlockPos::new(24, 4, 8);

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
    /// 相对原点的方块。
    cells: BTreeMap<[i32; 3], BlockId>,
    origin: BlockPos,
}

fn turned([x, y, z]: [i32; 3], turn: u8) -> [i32; 3] {
    (0..turn).fold([x, y, z], |[x, y, z], _| [z, y, -x])
}

impl Site {
    fn open(blocks: &[([i32; 3], &str)]) -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            let kiln = mw_world::BlockDef::solid(name, 0);
            reg.register(kiln).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in 0..3 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
        }
        world.drain_events();
        let id = |n: &str| reg.lookup(&format!("base:{n}")).unwrap();
        let cells: BTreeMap<_, _> = blocks.iter().map(|(d, n)| (*d, id(n))).collect();
        let chests = Containers::new(&reg, 64);
        let mut s = Self {
            reg,
            world,
            state,
            chests,
            cells,
            origin: GROUND,
        };
        for (d, id) in s.cells.clone() {
            s.world.set_block(GROUND.offset(d), id);
        }
        assert!(s.settle().is_empty());
        s
    }

    fn settle(&mut self) -> Vec<mw_factory_host::Dropped> {
        let events = self.world.drain_events();
        self.state
            .on_events_with_chests(&self.world, &events, &events, &mut self.chests)
    }

    fn item(&self, name: &str) -> u32 {
        self.state.industry.items().id(name).unwrap().0
    }

    fn at(&self, d: [i32; 3]) -> BlockPos {
        self.origin.offset(d)
    }

    fn put(&mut self, d: [i32; 3], name: &str, n: u32) {
        let (at, item) = (self.at(d), self.item(name));
        let c = self.chests.chest_at(&self.world, at).unwrap();
        assert_eq!(c.write().unwrap().give(Stack { item, count: n }), n);
    }

    fn has(&mut self, d: [i32; 3], name: &str) -> u32 {
        let (at, item) = (self.at(d), self.item(name));
        let c = self.chests.chest_at(&self.world, at).unwrap();
        let n = c.read().unwrap().held(item).unwrap_or(0);
        n
    }

    /// 整个搬到 `to`，转 `turn` 个直角。之后的相对坐标都是转过的。
    fn haul(&mut self, to: BlockPos, turn: u8) {
        let from = self.origin;
        let moved = |d: [i32; 3]| to.offset(turned(d, turn));
        let hauls: Vec<_> = self
            .cells
            .keys()
            .map(|d| Haul {
                from: from.offset(*d),
                to: moved(*d),
                turn,
            })
            .collect();
        self.state.haul(&hauls);
        // 箱子的内容归宿主搬。
        let mut boxes = Vec::new();
        for h in &hauls {
            if let Some(c) = self.chests.chest_at(&self.world, h.from) {
                let mut c = c.write().unwrap();
                while let Some(s) = c.take(64, &|_| true) {
                    boxes.push((h.to, s));
                }
            }
        }
        let mut aboard = Vec::new();
        let old = std::mem::take(&mut self.cells);
        let gone = old.iter().map(|(d, b)| (from.offset(*d), *b, AIR));
        let new = old.iter().map(|(d, b)| (moved(*d), AIR, *b));
        for (pos, old, new) in gone.chain(new) {
            if pos.y >= DECK.y {
                self.world.set_annex(pos, new);
                aboard.push(WorldEvent::BlockChanged { pos, old, new });
            } else {
                self.world.set_block(pos, new);
            }
        }
        self.cells = old.into_iter().map(|(d, b)| (turned(d, turn), b)).collect();
        self.origin = to;
        for (at, s) in boxes {
            let c = self.chests.chest_at(&self.world, at).unwrap();
            assert_eq!(c.write().unwrap().give(s), s.count);
        }
        let left = self
            .state
            .aboard_changed(&self.world, &aboard, &mut self.chests);
        assert!(left.is_empty(), "搬家时掉了货：{left:?}");
        let left = self.settle();
        assert!(left.is_empty(), "搬家时掉了货：{left:?}");
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 100 {
            self.state.advance(100).unwrap();
        }
    }

    fn moving(&self) -> u32 {
        self.state.industry.pipes().in_transit()
    }
}

#[test]
fn a_filtered_line_keeps_its_way_through_every_turn() {
    let (from, to) = ([0, 0, 0], [3, 0, 0]);
    for (first, second) in [(0, 2), (1, 0), (2, 1), (3, 3)] {
        let mut s = Site::open(&[
            (from, "chest"),
            ([1, 0, 0], "pipe_filter"),
            ([2, 0, 0], "pipe_t0"),
            (to, "chest"),
        ]);
        s.put(from, "coal", 60);
        s.put(from, "stick", 5);
        let gate = s.at([1, 0, 0]);
        s.state.industry.set_pipe_filter(gate, &["coal"]).unwrap();
        s.settle();
        s.run(2_500);
        let mid = s.moving();
        assert!(mid > 0 && s.has(from, "coal") < 60);

        let mut spots = [from, to, [1, 0, 0]];
        for (place, turn) in [(DECK, first), (LATER, second)] {
            let before = s.moving();
            s.haul(place, turn);
            spots = spots.map(|d| turned(d, turn));
            let [a, b, gate] = spots;
            assert_eq!(s.moving(), before, "管里的货跟着走，转 {turn}");
            let coal = s.item("coal");
            let gate = s.at(gate);
            assert_eq!(s.state.industry.pipes().filter_at(gate), [coal]);
            let (left, got) = (s.has(a, "coal"), s.has(b, "coal"));
            assert_eq!(left + s.moving() + got, 60);
            s.run(3_000);
            assert!(s.has(b, "coal") > got, "转 {turn} 后没照原样送");
            assert!(s.has(a, "coal") < left);
        }
        s.run(20_000);
        let [a, b, _] = spots;
        assert_eq!((s.has(a, "coal"), s.has(b, "coal")), (0, 60));
        assert_eq!((s.has(a, "stick"), s.has(b, "stick")), (5, 0));
    }
}

#[test]
fn a_sorter_keeps_sending_each_kind_to_the_same_chest() {
    let (from, ahead, side) = ([0, 0, 0], [4, 0, 0], [2, 0, -2]);
    let mut s = Site::open(&[
        (from, "chest"),
        ([1, 0, 0], "pipe_t0"),
        ([2, 0, 0], "pipe_sorter"),
        ([3, 0, 0], "pipe_t0"),
        (ahead, "chest"),
        ([2, 0, -1], "pipe_t0"),
        (side, "chest"),
    ]);
    s.put(from, "coal", 40);
    s.put(from, "stick", 40);
    // 出口按坐标排：第 0 个朝旁边，第 1 个朝前。转三个直角以后正好对调。
    let fork = s.at([2, 0, 0]);
    let industry = &mut s.state.industry;
    industry.configure(fork, "list:0:coal").unwrap();
    industry.configure(fork, "list:1:stick").unwrap();
    s.settle();
    s.run(5_000);
    assert!(s.moving() > 0 && s.has(side, "coal") > 0);
    assert_eq!((s.has(side, "stick"), s.has(ahead, "coal")), (0, 0));

    let before = s.moving();
    s.haul(DECK, 3);
    assert_eq!(s.moving(), before);
    let [from, ahead, side] = [from, ahead, side].map(|d| turned(d, 3));
    s.run(60_000);
    assert_eq!((s.has(side, "coal"), s.has(ahead, "stick")), (40, 40));
    assert_eq!((s.has(side, "stick"), s.has(ahead, "coal")), (0, 0));
    assert_eq!(s.has(from, "coal") + s.has(from, "stick") + s.moving(), 0);
}

#[test]
fn fluid_lines_and_tanks_keep_every_drop() {
    let (from, to) = ([0, 0, 0], [3, 0, 0]);
    let mut s = Site::open(&[
        (from, "tank"),
        ([1, 0, 0], "fluid_pipe_t0"),
        ([2, 0, 0], "fluid_pipe_t0"),
        (to, "tank"),
    ]);
    let at = s.at(from);
    let tank = s.state.tanks.tank_at(&s.world, at).unwrap();
    assert_eq!(tank.write().unwrap().fill(1, 3_000).unwrap(), 3_000);
    let held = |s: &mut Site, d| {
        let at = s.at(d);
        let t = s.state.tanks.tank_at(&s.world, at).unwrap();
        let n = t.read().unwrap().amount();
        n
    };
    s.settle();
    s.run(1_000);
    let mid = s.state.industry.fluid_pipes().in_transit();
    assert!(mid > 0 && held(&mut s, from) < 3_000);
    let (mut a, mut b) = (from, to);
    for (place, turn) in [(DECK, 0), (LATER, 2)] {
        s.haul(place, turn);
        (a, b) = (turned(a, turn), turned(b, turn));
        let got = held(&mut s, b);
        s.run(1_000);
        let mid = s.state.industry.fluid_pipes().in_transit();
        assert_eq!(held(&mut s, a) + mid + held(&mut s, b), 3_000);
        assert!(held(&mut s, b) > got, "转 {turn} 后没照原样流");
    }
}

#[test]
fn a_line_left_half_behind_hands_its_goods_back() {
    let (from, to) = ([0, 0, 0], [3, 0, 0]);
    let mut s = Site::open(&[
        (from, "chest"),
        ([1, 0, 0], "pipe_t0"),
        ([2, 0, 0], "pipe_t0"),
        (to, "chest"),
    ]);
    s.put(from, "coal", 60);
    s.settle();
    s.run(2_500);
    let (left, mid, got) = (s.has(from, "coal"), s.moving(), s.has(to, "coal"));
    assert!(mid > 0);
    // 只有后一节管子上了车。
    let (old, new) = (s.at([2, 0, 0]), DECK);
    let hauls = [(old, new)].map(|(from, to)| Haul { from, to, turn: 0 });
    s.state.haul(&hauls);
    let pipe = s.reg.lookup("base:pipe_t0").unwrap();
    s.world.set_block(old, AIR);
    s.world.set_annex(new, pipe);
    let event = WorldEvent::BlockChanged {
        pos: new,
        old: AIR,
        new: pipe,
    };
    let mut back = s.state.aboard_changed(&s.world, &[event], &mut s.chests);
    back.extend(s.settle());
    let back: u32 = back.iter().flat_map(|d| &d.items).map(|i| i.1).sum();
    assert_eq!(s.moving(), 0);
    assert_eq!(
        s.has(from, "coal") + s.has(to, "coal") + back,
        left + mid + got
    );
}
