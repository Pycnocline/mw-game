//! 服务端的喂料漏斗：漏斗把矿送进粉碎机，机器下方的漏斗接走成品，风机直接带动；
//! 各检查点上现场运行与“存档状态 + 日志重放”得到同一份账。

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

const FEED: BlockPos = BlockPos::new(10, 4, 1);
const MILL: BlockPos = BlockPos::new(10, 3, 1);
const DRAIN: BlockPos = BlockPos::new(10, 2, 1);
const COUNT: u32 = 4;
const CHECKPOINTS: [u64; 4] = [1_300, 1_700, 9_000, 60_000];

const LAYOUT: [(&str, BlockPos); 4] = [
    ("base:hopper_floor", FEED),
    ("base:crusher", MILL),
    ("base:hopper_floor", DRAIN),
    ("base:wind_hub", BlockPos::new(11, 3, 1)),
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
    let ore = items.id("iron_ore").unwrap();
    let mut c = Containers::new(items);
    let mut feed = vec![None; 5];
    feed[0] = Some(ItemStack::new(ore, COUNT));
    c.set_slots(arr(FEED), feed);
    c.set_slots(arr(DRAIN), vec![None; 5]);
    c
}

/// （上面漏斗的矿，机器进料口的矿，机器出料口的粉，下面漏斗的粉）。
fn totals(host: &mut FactoryHost, chests: &Containers) -> [u32; 4] {
    let industry = &host.state_mut().industry;
    let id = |k: &str| industry.items().id(k).unwrap().0;
    let (ore, dust) = (id("iron_ore"), id("iron_dust"));
    let count = |p: BlockPos, i| chests.get(arr(p)).unwrap().count_of(i);
    let (fed, made) = industry
        .read_machine(MILL, |m| (m.input.count(ore), m.output.count(dust)))
        .unwrap();
    [count(FEED, ore), fed, made, count(DRAIN, dust)]
}

#[test]
fn a_server_hopper_feeds_a_machine_and_replays_to_the_same_ledger() {
    let mut server = server_chests();
    let mut live = line_host();
    let mut seen = BTreeMap::new();
    let terrain = snapshot();
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    for now in (0..=60_000).step_by(100) {
        live.step_chests(&terrain, &revs, now, &mut server).unwrap();
        if CHECKPOINTS.contains(&now) {
            seen.insert(now, totals(&mut live, &server));
        }
    }
    assert_eq!(seen[&1_300][0], COUNT - 3, "一个周期送一件");
    assert_eq!(
        seen[&60_000],
        [0, 0, 0, COUNT * 3 / 2],
        "成品全进下面的漏斗"
    );

    for (&when, &want) in &seen {
        let dir = tempfile::tempdir().unwrap();
        let mut log = HandoffLog::open(dir.path()).unwrap();
        log.beat(when).unwrap();
        let mut st = host_state_with(Some(line_host()), &LAYOUT);
        let items = pack_wire::build(&plan()).unwrap().0;
        st.chests = ChestHost::new(Arc::new(items));
        let fresh = server_chests();
        for p in [FEED, DRAIN] {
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
