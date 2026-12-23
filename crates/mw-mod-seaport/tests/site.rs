//! 港口接线：认出调度台和岸桥、配航线、供电、进出货、拆除与存档。

use mw_runtime::{from_i64, Coord};
use mw_world::{
    coord, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, CHUNK_SIZE,
};
use std::collections::BTreeMap;

use mw_mod_seaport::{
    Berth, DockIo, DockStall, SeaportSite, BERTH_OUT, CRANE_POWER, DESK_POWER, MAX_ROUTE,
};

const A: BlockPos = BlockPos::new(4, 8, 4);
/// 与 `A` 隔 160 格，走 10 秒。
const B: BlockPos = BlockPos::new(164, 8, 4);

/// 每座调度台一格进货、一格出货。
#[derive(Default)]
struct Docks {
    inp: BTreeMap<BlockPos, BTreeMap<u32, u64>>,
    out: BTreeMap<BlockPos, BTreeMap<u32, u64>>,
    /// 出货格各能放多少件。
    cap: u64,
}

impl DockIo for Docks {
    fn pull(&mut self, desk: BlockPos, room: u64) -> Vec<(u32, u64)> {
        let mut left = room;
        let goods = self.inp.entry(desk).or_default();
        goods
            .iter_mut()
            .map(|(&item, have)| {
                let n = left.min(*have);
                left -= n;
                *have -= n;
                (item, n)
            })
            .collect()
    }

    fn push(&mut self, desk: BlockPos, item: u32, n: u64) -> u64 {
        let have = self.out.entry(desk).or_default().entry(item).or_default();
        let put = n.min(self.cap - *have);
        *have += put;
        put
    }
}

struct Harbour {
    world: World,
    site: SeaportSite,
    docks: Docks,
    reg: Registry,
}

impl Harbour {
    fn new() -> Self {
        Self::new_at(coord(0))
    }

    /// 只载入东西方向从 `origin` 起的一段区块。
    fn new_at(origin: Coord) -> Self {
        let mut reg = Registry::new();
        for name in ["base:desk", "base:crane", "base:water", "base:stone"] {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
        let mut world = World::new();
        let west = origin / coord(CHUNK_SIZE);
        for x in west - 1..=west + (B.x + 16) / coord(CHUNK_SIZE) {
            for z in -1..4 {
                for y in -1..2 {
                    world.insert_chunk(ChunkPos { x, y, z }, Chunk::default());
                }
            }
        }
        let docks = Docks {
            cap: 1_000,
            ..Docks::default()
        };
        let site = SeaportSite::new(&reg, "desk", "crane");
        let mut h = Self {
            world,
            site,
            docks,
            reg,
        };
        h.sync();
        h
    }

    fn id(&self, name: &str) -> BlockId {
        self.reg.lookup(name).unwrap()
    }

    fn set(&mut self, pos: BlockPos, name: &str) {
        let id = self.id(name);
        self.world.set_block(pos, id);
    }

    fn sync(&mut self) -> Vec<(BlockPos, BTreeMap<u32, u64>)> {
        let events = self.world.drain_events();
        self.site.apply(&self.world, &events)
    }

    /// 两头各一座调度台、一台靠水的岸桥，都通电、同一个航线号。
    fn pair() -> Self {
        let mut h = Self::new();
        for desk in [A, B] {
            h.set(desk, "base:desk");
            h.set(desk.offset([6, 0, 0]), "base:crane");
            h.set(desk.offset([6, -3, BERTH_OUT]), "base:water");
        }
        h.sync();
        for desk in [A, B] {
            assert!(h.site.set_route(desk, 7));
            h.site.set_power(desk, true);
        }
        h
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.site.advance(50, &mut self.docks);
        }
    }

    fn stall(&self, desk: BlockPos) -> Option<DockStall> {
        self.site.view(desk).unwrap().stall
    }
}

#[test]
fn goods_cross_and_come_out_of_the_far_desk() {
    let mut h = Harbour::pair();
    h.docks.inp.entry(A).or_default().insert(3, 100);
    // 两箱 8 秒，等 20 秒，走 10 秒，卸两箱 8 秒，再留 1 秒余量。
    h.run(47_000);
    assert_eq!(h.docks.out[&B][&3], 100);
    assert_eq!(h.docks.inp[&A][&3], 0);
    assert_eq!(h.stall(A), None);
}

#[test]
fn each_missing_thing_is_named_in_order() {
    let mut h = Harbour::new();
    h.set(A, "base:desk");
    h.sync();
    assert_eq!(h.stall(A), Some(DockStall::NoRoute));
    assert!(!h.site.set_route(A, MAX_ROUTE + 1));
    assert!(!h.site.set_route(B, 7));
    h.site.set_route(A, 7);
    assert_eq!(h.stall(A), Some(DockStall::NoPartner));
    h.set(B, "base:desk");
    h.sync();
    h.site.set_route(B, 7);
    assert_eq!(h.stall(A), Some(DockStall::NoCrane));
    let crane = A.offset([6, 0, 0]);
    h.set(crane, "base:crane");
    h.sync();
    assert_eq!(h.stall(A), Some(DockStall::NoWater));
    // 水后挖好的，重新放一次岸桥就认得。
    h.set(crane.offset([0, -1, BERTH_OUT + 2]), "base:water");
    h.set(crane, "base:stone");
    h.set(crane, "base:crane");
    h.sync();
    assert_eq!(h.stall(A), Some(DockStall::Power));
    h.site.set_power(A, true);
    assert_eq!(h.stall(A), None);
}

#[test]
fn a_third_desk_waits_and_takes_over_when_one_leaves() {
    let mut h = Harbour::pair();
    let c = BlockPos::new(84, 8, 4);
    h.set(c, "base:desk");
    h.sync();
    h.site.set_route(c, 7);
    assert_eq!(h.stall(c), Some(DockStall::RouteTaken));
    assert!(h.site.set_route(B, 0));
    assert_eq!(h.site.view(c).unwrap().partner, Some(A));
}

#[test]
fn power_is_asked_for_cranes_only_when_linked() {
    let mut h = Harbour::pair();
    let each = DESK_POWER + CRANE_POWER;
    assert_eq!(h.site.demands(), vec![(A, each), (B, each)]);
    h.site.set_route(A, 0);
    assert_eq!(h.site.demands(), vec![(A, DESK_POWER), (B, DESK_POWER)]);
}

#[test]
fn an_unpowered_desk_does_not_load() {
    let mut h = Harbour::pair();
    h.site.set_power(A, false);
    h.docks.inp.entry(A).or_default().insert(3, 64);
    h.run(120_000);
    let v = h.site.view(A).unwrap();
    assert_eq!((v.outbound[&3], v.voyage.unwrap().loaded), (64, 0));
}

#[test]
fn breaking_a_desk_returns_what_it_held_and_what_sailed() {
    let mut h = Harbour::pair();
    h.docks.inp.entry(A).or_default().insert(3, 200);
    h.run(6_000);
    assert_eq!(h.site.view(A).unwrap().voyage.unwrap().loaded, 64);
    h.set(A, "base:stone");
    let gone = h.sync();
    assert_eq!(gone, vec![(A, BTreeMap::from([(3, 200)]))]);
    assert_eq!(h.stall(B), Some(DockStall::NoPartner));
}

#[test]
fn saving_midway_changes_nothing_and_unloaded_ports_keep_sailing() {
    let mut h = Harbour::pair();
    h.docks.inp.entry(A).or_default().insert(3, 100);
    h.run(15_000);
    let bytes = h.site.save();
    let mut back = SeaportSite::new(&h.reg, "desk", "crane");
    back.load(&bytes).unwrap();
    assert_eq!(back.save(), bytes);
    assert!(back.load(&bytes[..bytes.len() - 1]).is_err());
    assert_eq!(back.save(), bytes, "坏档不动现有状态");
    // 读档后一个区块都没载入，船照走。
    h.site = back;
    h.run(32_000);
    assert_eq!(h.docks.out[&B][&3], 100);
}

#[test]
fn the_ship_berths_under_the_middle_of_the_cranes() {
    let mut h = Harbour::pair();
    let berth = |x| Berth {
        at: [x, 5, A.z + coord(BERTH_OUT)],
        turn: 0,
    };
    assert_eq!(h.site.berth(A), Some(berth(A.x + 6)));
    // 再加一台相隔 14 格的，船就停在两台中间。
    let second = A.offset([20, 0, 0]);
    h.set(second, "base:crane");
    h.set(second.offset([0, -3, BERTH_OUT]), "base:water");
    h.sync();
    assert_eq!(h.site.berth(A), Some(berth(A.x + 13)));
    assert_eq!(h.site.berth(A).map(|b| b.seaward()), Some([0, 1]));
    assert_eq!(h.site.berth(A.offset([0, 1, 0])), None);
}

#[test]
fn a_far_harbour_keeps_its_exact_cells_through_a_save() {
    for base in [0, 1 << 30, 99_900_000_000, -99_900_000_000]
        .into_iter()
        .filter_map(from_i64)
    {
        let mut h = Harbour::new_at(base);
        let desk = BlockPos::new(base + A.x, A.y, A.z);
        h.set(desk, "base:desk");
        h.set(desk.offset([7, 0, 0]), "base:crane");
        h.set(desk.offset([7, -3, BERTH_OUT]), "base:water");
        h.sync();
        let want = Some(Berth {
            at: [desk.x + coord(7), 5, desk.z + coord(BERTH_OUT)],
            turn: 0,
        });
        assert_eq!(h.site.berth(desk), want);
        let bytes = h.site.save();
        let mut back = SeaportSite::new(&h.reg, "desk", "crane");
        back.load(&bytes).unwrap();
        assert_eq!(back.berth(desk), want);
    }
}
