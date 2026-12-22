//! 崩溃注入：箱子经分拣口把铜粉、铁粉分到两只服务端箱子，现场运行与“存档状态 + 日志重放”
//! 在每个检查点得到同一份内容。日志里只有一条记录：给分拣口设置两个出口的名单。
//!
//! 手算：源箱放铜粉 20、铁粉 20。0 号出口（坐标靠前的 z=5）通 A 箱，只收铜粉；
//! 1 号出口（z=7）通 B 箱，只收铁粉。足够长的时间后 A 箱 20 铜粉、B 箱 20 铁粉，源箱和管里都空。

use super::domain_tests::{host_state_with, plan, registry};
use super::FactoryHost;
use crate::authority::chests::ChestHost;
use crate::authority::handoff::{AppliedOp, HandoffLog, Ledger};
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::terrain::TerrainSnapshot;
use mw_items::ItemStack;
use mw_journal::{DomainStage, Handoff};
use mw_mod_containers::Containers;
use mw_mod_factory::{apply_in, check_in, list_item, FactoryOp, FactoryStage, Intent, Kind};
use mw_session::Digest;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const SRC: BlockPos = BlockPos::new(0, 1, 6);
const FORK: BlockPos = BlockPos::new(2, 1, 6);
const A: BlockPos = BlockPos::new(2, 1, 4);
const B: BlockPos = BlockPos::new(2, 1, 8);
const BLOCKS: [(&str, BlockPos); 7] = [
    ("base:chest", SRC),
    ("base:pipe_t0", BlockPos::new(1, 1, 6)),
    ("base:pipe_sorter", FORK),
    ("base:pipe_t0", BlockPos::new(2, 1, 5)),
    ("base:chest", A),
    ("base:pipe_t0", BlockPos::new(2, 1, 7)),
    ("base:chest", B),
];
const STOCK: u32 = 20;
const STEP_MS: u64 = 100;
const CHECKPOINTS: [u64; 4] = [1_000, 3_000, 8_000, 60_000];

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
    for (name, at) in BLOCKS {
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

fn item_ids(host: &mut FactoryHost) -> (u32, u32) {
    let items = host.state_mut().industry.items();
    (
        items.id("copper_dust").unwrap().0,
        items.id("iron_dust").unwrap().0,
    )
}

/// 存档里的服务端箱子：源箱有货，两只终点箱是空的。
fn stock_chests(c: &mut Containers, copper: u32, iron: u32) {
    let mut src = vec![None; 27];
    src[0] = Some(ItemStack::new(mw_items::ItemId(copper), STOCK));
    src[1] = Some(ItemStack::new(mw_items::ItemId(iron), STOCK));
    c.set_slots(arr(SRC), src);
    c.set_slots(arr(A), vec![None; 27]);
    c.set_slots(arr(B), vec![None; 27]);
}

/// （源箱铜、源箱铁、A 铜、A 铁、B 铜、B 铁、管里在途）。
type Totals = (u32, u32, u32, u32, u32, u32, u32);

fn totals(host: &mut FactoryHost, server: &Containers) -> Totals {
    let (cu, fe) = item_ids(host);
    let n = |p: BlockPos, i: u32| server.get(arr(p)).unwrap().count_of(i);
    let flying = host.state_mut().industry.pipes().in_transit();
    (
        n(SRC, cu),
        n(SRC, fe),
        n(A, cu),
        n(A, fe),
        n(B, cu),
        n(B, fe),
        flying,
    )
}

/// 给分拣口设置两个出口的名单，得到暂存差量。
fn list_stage(host: &FactoryHost) -> FactoryStage {
    let mut stage = FactoryStage::default();
    for (exit, key) in [(0, "copper_dust"), (1, "iron_dust")] {
        let intent = Intent {
            expect_rev: None,
            op: FactoryOp {
                kind: Kind::Configure,
                pos: arr(FORK),
                item: list_item(exit, &[key]),
                n: 1,
            },
        };
        let view = host.view();
        let checked = check_in(&view, &intent).unwrap();
        apply_in(&view, &mut stage, &checked.plan).unwrap();
    }
    stage
}

fn prepare(host: &mut FactoryHost, server: &mut Containers) {
    host.step_chests(&snapshot(), &revs(), 0, server).unwrap();
    // 管网要能从世界里扫出来：源箱接入口、两个出口各接一只箱子。
    let lost = host
        .state
        .on_events(&host.mirror, &[], &mut host.containers);
    assert!(lost.is_empty());
    assert_eq!(
        host.state_mut().industry.pipes().tree_count(),
        1,
        "岔口管网建成"
    );
}

#[test]
fn a_sorter_list_survives_a_crash_and_replays_to_the_same_chests() {
    let items = pack_wire::build(&plan()).unwrap().0;
    let mut server = Containers::new(Arc::new(items));
    let mut live = line_host();
    let (cu, fe) = item_ids(&mut live);
    stock_chests(&mut server, cu, fe);
    prepare(&mut live, &mut server);
    let stage = list_stage(&live);
    let part = live.part(&stage).unwrap();
    live.commit(&stage).unwrap();
    let mut seen = BTreeMap::new();
    let (terrain, revisions) = (snapshot(), revs());
    for now in (STEP_MS..=60_000).step_by(STEP_MS as usize) {
        live.step_chests(&terrain, &revisions, now, &mut server)
            .unwrap();
        let t = totals(&mut live, &server);
        // 每一刻都守恒：每批货只在一处。
        assert_eq!(
            t.0 + t.1 + t.2 + t.3 + t.4 + t.5 + t.6,
            2 * STOCK,
            "{now} 毫秒"
        );
        if CHECKPOINTS.contains(&now) {
            seen.insert(now, t);
        }
    }
    let end = seen[&60_000];
    assert_eq!(end, (0, 0, STOCK, 0, 0, STOCK, 0), "各归各的出口，管里空了");
    assert!(seen[&1_000].6 > 0, "早期检查点货物还在路上");

    for (&at, &want) in &seen {
        let dir = tempfile::tempdir().unwrap();
        let mut log = HandoffLog::open(dir.path()).unwrap();
        log.applied(&AppliedOp {
            player: 1,
            op: 1,
            now_ms: 0,
            ledger: Ledger::Command,
            digest: Digest(7),
            handoff: Handoff::None,
            pre: vec![(part.name.clone(), part.pre)],
            domains: vec![DomainStage {
                name: part.name.clone(),
                post_rev: part.post,
                stage: part.stage.clone(),
            }],
            receipt: &[],
        })
        .unwrap();
        log.beat(at).unwrap();
        // 崩溃后的状态：存档里是没设过名单的初始世界与满的源箱。
        let mut st = host_state_with(Some(line_host()), &BLOCKS);
        let items = pack_wire::build(&plan()).unwrap().0;
        st.chests = ChestHost::new(Arc::new(items));
        stock_chests(&mut st.chests.containers, cu, fe);
        st.sync_factory().unwrap();
        let host = st.factory.as_mut().unwrap();
        host.sync_chests.refresh(
            &host.containers,
            &super::chest_source::ServerChests(&mut st.chests.containers),
        );
        let lost = host
            .state
            .on_events(&host.mirror, &[], &mut host.containers);
        assert!(lost.is_empty());
        st.handoff = Some(log);
        let out = recover(&mut st, 0).unwrap();
        assert_eq!((out.redone, out.factory_ms), (1, at));
        let host = st.factory.as_mut().unwrap();
        assert_eq!(totals(host, &st.chests.containers), want, "{at} 毫秒");
    }
}
