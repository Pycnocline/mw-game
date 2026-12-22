//! 崩溃注入：机器经管线把成品搬进服务端箱子，现场运行与“存档状态 + 日志重放”得到同一份箱子内容。
//! 粉碎机每批 2 矿出 3 粉，8 矿四批共 12 粉，全部做完后整数守恒：箱子里 12 粉，机器和管里都空。

mod locks;

use super::domain_tests::{host_state_with, insert_stage, plan, registry, POS};
use super::FactoryHost;
use crate::authority::chests::ChestHost;
use crate::authority::handoff::{AppliedOp, HandoffLog, Ledger};
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::terrain::TerrainSnapshot;
use mw_journal::{DomainStage, Handoff};
use mw_mod_containers::Containers;
use mw_session::Digest;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const GEN: BlockPos = BlockPos::new(0, 1, 1);
const CABLE: BlockPos = BlockPos::new(1, 1, 1);
const PIPE_A: BlockPos = BlockPos::new(3, 1, 1);
const PIPE_B: BlockPos = BlockPos::new(4, 1, 1);
const CHEST: BlockPos = BlockPos::new(5, 1, 1);
const STEP_MS: u64 = 100;
const CHECKPOINTS: [u64; 4] = [8_000, 30_000, 60_000, 120_000];

fn pos_arr(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

fn line_host() -> FactoryHost {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    FactoryHost::open(&registry(), items, &recipes, 1, None, 0).expect("factory")
}

fn snapshot() -> TerrainSnapshot {
    let reg = registry();
    let mut chunk = Chunk::filled(AIR);
    for (name, at) in [
        ("base:generator", GEN),
        ("base:cable", CABLE),
        ("base:crusher", POS),
        ("base:pipe_t0", PIPE_A),
        ("base:pipe_t0", PIPE_B),
        ("base:chest", CHEST),
    ] {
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

/// 服务端容器域：同一份物品表，箱子位置上已有一只空箱。
fn server_chests() -> Containers {
    let items = pack_wire::build(&plan()).unwrap().0;
    let mut c = Containers::new(Arc::new(items));
    c.set_slots(pos_arr(CHEST), vec![None; 27]);
    c
}

/// 开服后的初始工厂：燃料、管线箭头（机器 → 箱子）。
fn prepared(server: &mut Containers) -> FactoryHost {
    let mut host = line_host();
    host.step_chests(&snapshot(), &revs(), 0, server).unwrap();
    assert_eq!(host.state_mut().industry.add_fuel(GEN, "coal", 64), 64);
    assert!(host.state.conduits.set_arrow(&host.mirror, PIPE_B, CHEST));
    let lost = host
        .state
        .on_events(&host.mirror, &[], &mut host.containers);
    assert!(lost.is_empty());
    host
}

/// （箱子里的铜粉，粉碎机里的铜矿，粉碎机里的铜粉）。
fn totals(host: &mut FactoryHost, server: &Containers) -> (u32, u32, u32) {
    let ids = |host: &mut FactoryHost, n: &str| host.state_mut().industry.items().id(n).unwrap().0;
    let (ore, dust) = (ids(host, "copper_ore"), ids(host, "copper_dust"));
    let chest = server.get(pos_arr(CHEST)).unwrap().count_of(dust);
    let (m_ore, m_dust) = host
        .state_mut()
        .industry
        .with_machine(POS, |m| (m.input.count(ore), m.output.count(dust)))
        .unwrap();
    (chest, m_ore, m_dust)
}

#[test]
fn goods_moved_into_a_server_chest_replay_to_the_same_content() {
    let mut server = server_chests();
    let mut live = prepared(&mut server);
    let stage = insert_stage(&live, 8, None).unwrap();
    let part = live.part(&stage).unwrap();
    let mut seen = BTreeMap::new();
    let (terrain, revisions) = (snapshot(), revs());
    for now in (STEP_MS..=120_000).step_by(STEP_MS as usize) {
        if now == 2500 {
            live.commit(&stage).unwrap();
        }
        live.step_chests(&terrain, &revisions, now, &mut server)
            .unwrap();
        if CHECKPOINTS.contains(&now) {
            seen.insert(now, totals(&mut live, &server));
        }
    }
    // 手算：8 矿四批共 12 粉，足够长的时间后全在箱子里，机器里空了。
    assert_eq!(seen[&120_000], (12, 0, 0));
    assert!(seen[&8_000].0 < 12, "中途检查点货物还在路上");

    for (&at, &want) in &seen {
        let dir = tempfile::tempdir().unwrap();
        let mut log = HandoffLog::open(dir.path()).unwrap();
        log.applied(&AppliedOp {
            player: 1,
            op: 1,
            now_ms: 2500,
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
        // 崩溃后的状态：存档里的初始工厂与空箱子，日志重放负责其余。
        let mut st = host_state_with(
            Some(line_host()),
            &[
                ("base:generator", GEN),
                ("base:cable", CABLE),
                ("base:pipe_t0", PIPE_A),
                ("base:pipe_t0", PIPE_B),
                ("base:chest", CHEST),
            ],
        );
        let items = pack_wire::build(&plan()).unwrap().0;
        st.chests = ChestHost::new(Arc::new(items));
        st.chests
            .containers
            .set_slots(pos_arr(CHEST), vec![None; 27]);
        st.sync_factory().unwrap();
        let host = st.factory.as_mut().unwrap();
        assert_eq!(host.state_mut().industry.add_fuel(GEN, "coal", 64), 64);
        host.sync_chests.refresh(
            &host.containers,
            &super::chest_source::ServerChests(&mut st.chests.containers),
        );
        assert!(host.state.conduits.set_arrow(&host.mirror, PIPE_B, CHEST));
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
