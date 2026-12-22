//! 崩溃注入：机器在运转时，现场运行与“存档状态 + 日志重放”得到同一个工厂状态。
//! 发电机、电缆、粉碎机一排，2.5 秒放入 8 个铜矿；预期值由配方手算：每批 2 矿出 3 粉，
//! 8 矿四批共 12 粉，到 8 秒时全部做完。

use super::domain_tests::{host_state_with, insert_stage, plan, registry, POS};
use super::FactoryHost;
use crate::authority::handoff::{AppliedOp, HandoffLog, Ledger};
use crate::authority::handoff_replay::recover;
use crate::authority::pack_wire;
use crate::authority::terrain::TerrainSnapshot;
use mw_journal::{DomainStage, Handoff};
use mw_session::Digest;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;

const GEN: BlockPos = BlockPos::new(0, 1, 1);
const CABLE: BlockPos = BlockPos::new(1, 1, 1);
const STEP_MS: u64 = 100;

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

/// （粉碎机里的铜矿，粉碎机里的铜粉）。
fn machine(host: &mut FactoryHost) -> (u32, u32) {
    let ids =
        |host: &mut FactoryHost, name: &str| host.state_mut().industry.items().id(name).unwrap().0;
    let (ore, dust) = (ids(host, "copper_ore"), ids(host, "copper_dust"));
    host.state_mut()
        .industry
        .with_machine(POS, |m| (m.input.count(ore), m.output.count(dust)))
        .unwrap()
}

const CHECKPOINTS: [u64; 4] = [8_000, 30_000, 60_000, 120_000];

#[test]
fn a_running_machine_replays_to_the_same_state_as_the_live_run() {
    // 现场运行：每 100 毫秒推进一步，2.5 秒放入 8 个矿；记下各检查点的状态。
    let mut live = line_host();
    live.step(&snapshot(), &revs(), 0).unwrap();
    assert_eq!(live.state_mut().industry.add_fuel(GEN, "coal", 64), 64);
    let stage = insert_stage(&live, 8, None).unwrap();
    let part = live.part(&stage).unwrap();
    let mut seen = BTreeMap::new();
    let (terrain, revisions) = (snapshot(), revs());
    for now in (STEP_MS..=120_000).step_by(STEP_MS as usize) {
        if now == 2500 {
            live.commit(&stage).unwrap();
        }
        live.step(&terrain, &revisions, now).unwrap();
        if CHECKPOINTS.contains(&now) {
            seen.insert(now, machine(&mut live));
        }
    }
    // 手算：每批 2 矿出 3 粉，8 矿四批共 12 粉，足够长的时间后全部做完。
    assert_eq!(seen[&120_000], (0, 12));
    assert_ne!(seen[&8_000], seen[&120_000], "中途检查点要真的在运转中");

    // 崩溃后：从 0 秒的存档状态开始，日志里只有放入记录和检查点时刻的心跳。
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
        let mut st = host_state_with(
            Some(line_host()),
            &[("base:generator", GEN), ("base:cable", CABLE)],
        );
        st.sync_factory().unwrap();
        let host = st.factory.as_mut().unwrap();
        assert_eq!(host.state_mut().industry.add_fuel(GEN, "coal", 64), 64);
        st.handoff = Some(log);
        let out = recover(&mut st, 0).unwrap();
        assert_eq!((out.redone, out.factory_ms), (1, at));
        let host = st.factory.as_mut().unwrap();
        assert_eq!(machine(host), want, "{at} 毫秒");
        assert_eq!(host.clock_ms(), at);
    }
}
