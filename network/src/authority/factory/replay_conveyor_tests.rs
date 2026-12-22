//! 服务端的传送带与机械臂：风轮带动，货从源箱经带进目的箱，各检查点上现场运行与
//! “存档状态 + 日志重放”得到同一份账，且三处相加始终是最初的件数。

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
const DEST: BlockPos = BlockPos::new(15, 1, 1);
const COUNT: u32 = 8;
const CHECKPOINTS: [u64; 4] = [1_300, 1_700, 2_900, 9_000];

const fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

const LAYOUT: [(&str, BlockPos); 7] = [
    ("base:chest", SRC),
    ("base:robot_arm:west", at(11, 1, 1)),
    ("base:conveyor:west", at(12, 1, 1)),
    ("base:conveyor:west", at(13, 1, 1)),
    ("base:robot_arm:west", at(14, 1, 1)),
    ("base:chest", DEST),
    ("base:wind_hub", at(12, 1, 2)),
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
    for (name, pos) in LAYOUT {
        let block = reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}"));
        chunk.set(pos.local(), block);
    }
    TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    }
}

fn server_chests() -> Containers {
    let items = Arc::new(pack_wire::build(&plan()).unwrap().0);
    let dust = items.id("copper_dust").unwrap();
    let mut c = Containers::new(items);
    let mut src = vec![None; 27];
    src[0] = Some(ItemStack::new(dust, COUNT));
    c.set_slots(arr(SRC), src);
    c.set_slots(arr(DEST), vec![None; 27]);
    c
}

/// （源箱，目的箱，带上和爪里）。
fn totals(host: &mut FactoryHost, chests: &Containers) -> (u32, u32, u32) {
    let dust = host
        .state_mut()
        .industry
        .items()
        .id("copper_dust")
        .unwrap()
        .0;
    let count = |p: BlockPos| chests.get(arr(p)).unwrap().count_of(dust);
    (count(SRC), count(DEST), host.pipe_cargo().len() as u32)
}

#[test]
fn a_server_line_delivers_and_replays_to_the_same_ledger() {
    let mut server = server_chests();
    let mut live = line_host();
    let mut seen = BTreeMap::new();
    let terrain = snapshot();
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    for now in (0..=9_000).step_by(100) {
        live.step_chests(&terrain, &revs, now, &mut server).unwrap();
        if CHECKPOINTS.contains(&now) {
            let t = totals(&mut live, &server);
            assert_eq!(t.0 + t.1 + t.2, COUNT, "{now} 毫秒：不丢不复制");
            seen.insert(now, t);
        }
    }
    assert!(seen[&1_700].2 > 0, "有货在带上");
    assert_eq!(seen[&9_000], (0, COUNT, 0), "最后全部到目的箱");

    for (&when, &want) in &seen {
        let dir = tempfile::tempdir().unwrap();
        let mut log = HandoffLog::open(dir.path()).unwrap();
        log.beat(when).unwrap();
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
        recover(&mut st, 0).unwrap();
        let host = st.factory.as_mut().unwrap();
        assert_eq!(totals(host, &st.chests.containers), want, "{when} 毫秒");
    }
}
