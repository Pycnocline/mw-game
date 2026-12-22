//! 崩溃注入：传输节点把货从源箱经管子送进目的箱，货在管里行进。
//! 各检查点上，现场运行与“存档状态 + 日志重放”得到同一份（源箱、目的箱、在途）账，
//! 且三处相加始终等于最初的 8 件：不丢、不复制。

use super::domain_tests::{host_state_with, plan, registry};
use super::FactoryHost;
use crate::authority::chests::ChestHost;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::terrain::TerrainSnapshot;
use mw_items::ItemStack;
use mw_mod_containers::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const SRC: BlockPos = BlockPos::new(10, 1, 1);
const NODE: BlockPos = BlockPos::new(11, 1, 1);
const PIPE_A: BlockPos = BlockPos::new(12, 1, 1);
const PIPE_B: BlockPos = BlockPos::new(13, 1, 1);
const DEST: BlockPos = BlockPos::new(14, 1, 1);
const STEP_MS: u64 = 100;
const CHECKPOINTS: [u64; 5] = [1_500, 2_500, 3_500, 4_500, 9_000];
const LAYOUT: [(&str, BlockPos); 5] = [
    ("base:chest", SRC),
    ("base:transfer_node", NODE),
    ("base:pipe_t0", PIPE_A),
    ("base:pipe_t0", PIPE_B),
    ("base:chest", DEST),
];

fn arr(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

fn line_host() -> FactoryHost {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    FactoryHost::open(&registry(), items, &recipes, 1, None, 0).expect("factory")
}

fn snapshot() -> TerrainSnapshot {
    let reg = registry();
    let mut chunk = Chunk::filled(AIR);
    for (name, at) in LAYOUT {
        chunk.set(at.local(), reg.lookup(name).unwrap());
    }
    TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    }
}

fn revs() -> BTreeMap<[i32; 3], u64> {
    BTreeMap::from([([0, 0, 0], 1)])
}

/// 源箱里 8 件铜粉、目的箱空。
fn server_chests() -> Containers {
    let items = Arc::new(pack_wire::build(&plan()).unwrap().0);
    let dust = items.id("copper_dust").unwrap();
    let mut c = Containers::new(items);
    let mut src = vec![None; 27];
    src[0] = Some(ItemStack::new(dust, 8));
    c.set_slots(arr(SRC), src);
    c.set_slots(arr(DEST), vec![None; 27]);
    c
}

/// （源箱铜粉，目的箱铜粉，管里在途）。
fn totals(host: &mut FactoryHost, chests: &Containers) -> (u32, u32, u32) {
    let dust = host
        .state_mut()
        .industry
        .items()
        .id("copper_dust")
        .unwrap()
        .0;
    let at = |p: BlockPos| chests.get(arr(p)).unwrap().count_of(dust);
    (
        at(SRC),
        at(DEST),
        host.state_mut().industry.pipes().in_transit(),
    )
}

/// 带附加数据的物品（磨损的工具等）管线搬不了：节点跳过它，它留在原格，旁边的普通货照常送走。
#[test]
fn a_node_leaves_items_with_data_where_they_are() {
    let mut server = server_chests();
    let items = server.items().clone();
    let mut worn = ItemStack::new(items.id("coal").unwrap(), 1);
    worn.data = items.intern_data([("worn".to_owned(), vec![1])].into());
    assert!(worn.data.is_some());
    let dust = server.get(arr(SRC)).unwrap().slots()[0];
    let mut src = vec![None; 27];
    (src[0], src[1]) = (Some(worn), dust);
    server.set_slots(arr(SRC), src);
    let mut host = line_host();
    for now in (0..=9_000).step_by(STEP_MS as usize) {
        host.step_chests(&snapshot(), &revs(), now, &mut server)
            .unwrap();
    }
    assert_eq!(server.get(arr(SRC)).unwrap().slots()[0], Some(worn));
    assert_eq!(totals(&mut host, &server), (0, 8, 0));
}

#[test]
fn node_cargo_in_the_pipe_replays_to_the_same_ledger() {
    let mut server = server_chests();
    let mut live = line_host();
    let mut seen = BTreeMap::new();
    let (terrain, revisions) = (snapshot(), revs());
    for now in (0..=9_000).step_by(STEP_MS as usize) {
        live.step_chests(&terrain, &revisions, now, &mut server)
            .unwrap();
        if CHECKPOINTS.contains(&now) {
            let t = totals(&mut live, &server);
            assert_eq!(t.0 + t.1 + t.2, 8, "{now} 毫秒：不丢不复制");
            seen.insert(now, t);
        }
    }
    assert!(seen[&1_500].2 > 0, "1.5 秒时有货在管里");
    assert_eq!(seen[&9_000], (0, 8, 0), "最后全部到目的箱");

    for (&at, &want) in &seen {
        let dir = tempfile::tempdir().unwrap();
        let mut log = HandoffLog::open(dir.path()).unwrap();
        log.beat(at).unwrap();
        // 崩溃后的状态：存档里的初始工厂与初始箱子，日志重放负责其余。
        let mut st = host_state_with(Some(line_host()), &LAYOUT);
        let items = pack_wire::build(&plan()).unwrap().0;
        st.chests = ChestHost::new(Arc::new(items));
        let fresh = server_chests();
        for p in [SRC, DEST] {
            let slots = fresh.get(arr(p)).unwrap().slots().to_vec();
            st.chests.containers.set_slots(arr(p), slots);
        }
        st.sync_factory().unwrap();
        st.handoff = Some(log);
        let out = recover(&mut st, 0).unwrap();
        assert_eq!(out.factory_ms, at);
        let host = st.factory.as_mut().unwrap();
        assert_eq!(totals(host, &st.chests.containers), want, "{at} 毫秒");
    }
}

#[test]
fn the_host_reports_node_cargo_with_cells_and_the_wire_round_trips_it() {
    use crate::authority::{decode_marks, encode_marks};
    let mut server = server_chests();
    let mut host = line_host();
    let (terrain, revisions) = (snapshot(), revs());
    for now in (0..=1_500).step_by(STEP_MS as usize) {
        host.step_chests(&terrain, &revisions, now, &mut server)
            .unwrap();
    }
    let marks = host.pipe_cargo();
    assert_eq!(marks.len(), 1, "一包货在管里");
    assert_eq!(marks[0].cell, arr(PIPE_A));
    assert_eq!(marks[0].from, Some(arr(NODE)), "第一格从节点来");
    assert_eq!(marks[0].to, Some(arr(PIPE_B)));
    assert_eq!((marks[0].permille, marks[0].count), (500, 4));
    let wire = encode_marks(&marks).unwrap();
    assert_eq!(decode_marks(&wire).unwrap(), marks);
}
