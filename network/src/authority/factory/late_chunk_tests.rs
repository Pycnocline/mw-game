//! 天然区块晚几刻才到时，设备的结果要和一起到时一样：矿根、可空的结构格都可能在天然区块里。
use super::*;
use mw_packs::BlockStage;
use mw_world::{BlockAccess, BlockRegistry, Chunk, Registry, AIR};

const LOW: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const HIGH: ChunkPos = ChunkPos { x: 0, y: 1, z: 0 };

fn setup() -> (Registry, FactoryHost) {
    let packs = mw_packs::builtin();
    let ordered = packs.manifests();
    let plan = mw_runtime::PackPlan { ordered };
    let mut reg = Registry::new();
    mw_worldgen::Palette::register(&mut reg).unwrap();
    for stage in [
        BlockStage::Foundation,
        BlockStage::Structures,
        BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    let (items, recipes) = crate::authority::pack_wire::build(&plan).unwrap();
    let host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).unwrap();
    (reg, host)
}

/// 先给 `first`，十刻后再给 `late`。
fn arrive(host: &mut FactoryHost, first: (ChunkPos, &Chunk), late: (ChunkPos, &Chunk)) {
    for tick in 0..20 {
        let here = if tick < 10 {
            vec![first]
        } else {
            vec![first, late]
        };
        let snap = TerrainSnapshot {
            log: Default::default(),
            placements: 0,
            chunks: here.into_iter().map(|(p, c)| (p, c.clone())).collect(),
        };
        host.step(&snap, &BTreeMap::new(), tick * 50).unwrap();
    }
    assert!(host.mirror.block(late.0.origin()).is_some());
}

#[test]
fn a_drill_starts_when_the_ore_root_below_arrives_late() {
    let (reg, mut host) = setup();
    let id = |n: &str| reg.lookup(n).unwrap();
    let drill = BlockPos::new(4, 16, 8);
    let mut high = Chunk::filled(AIR);
    high.set(drill.local(), id("base:bulk_drill_t1"));
    let mut low = Chunk::filled(id("base:stone"));
    low.set(BlockPos::new(4, 15, 8).local(), id("base:ore_root_0"));
    arrive(&mut host, (HIGH, &high), (LOW, &low));
    let power = &host.state.industry.shop.factory.power;
    assert!(power.site_store(drill).is_some(), "钻机没有接上电网");
}

#[test]
fn a_kiln_forms_when_the_empty_chunk_above_arrives_late() {
    let (reg, mut host) = setup();
    let id = |n: &str| reg.lookup(n).unwrap();
    // 烟囱那一格可以空着，落在上面的区块里。
    let kiln = BlockPos::new(6, 13, 6);
    let mut low = Chunk::filled(AIR);
    low.set(kiln.local(), id("base:kiln_ctrl"));
    low.set(kiln.offset([-1, 0, 0]).local(), id("base:kiln_port"));
    let around = [[0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    let shell = (0..=2).flat_map(|x| around.map(|[_, y, z]| [x, y, z]));
    for at in (1..=3).map(|x| [x, 0, 0]).chain(shell) {
        low.set(kiln.offset(at).local(), id("base:kiln_brick"));
    }
    arrive(&mut host, (LOW, &low), (HIGH, &Chunk::filled(AIR)));
    assert!(host.state.structures.formed(kiln), "窑没有成形");
}
