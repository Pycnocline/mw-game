//! 工厂域的服务端一侧：修订、日志部分、提交、存档域与崩溃重放。

mod controller;

use super::*;
use crate::authority::pack_wire;
use crate::authority::state::AuthorityState;
use mw_mod_factory::{apply_in, check_in, FactoryOp, FactoryStage, Intent, Kind};
use mw_runtime::action::{Reject, Stage};
use mw_runtime::{ModuleSet, PackPlan, WorldConfig};
use mw_save::ChunkStore;
use mw_save::DirStore;
use mw_world::Registry;
use mw_world::{BlockRegistry, Chunk, NameTable, AIR};
use std::sync::Arc;

pub(super) const POS: BlockPos = BlockPos::new(2, 1, 1);

pub(super) fn plan() -> PackPlan {
    let ordered = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id))
        .collect();
    PackPlan { ordered }
}

pub(super) fn registry() -> Registry {
    let mut reg = Registry::new();
    let packs = mw_packs::builtin();
    let plan = plan();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    mw_circuit::register_blocks(&mut reg).unwrap();
    mw_sandbox::hopper::register_hopper_blocks(&mut reg).unwrap();
    reg
}

/// 一个放着粉碎机的工厂宿主（已推进一刻，机器已登记）。
pub(super) fn host_with_crusher(reg: &Registry, store: Option<&mut DirStore>) -> FactoryHost {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(reg, items, &recipes, 1, store, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), reg.lookup("base:crusher").unwrap());
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    host
}

/// 在宿主的视图上核对“向粉碎机放入 n 个铜矿”，得到暂存差量。
pub(super) fn insert_stage(
    host: &FactoryHost,
    n: u32,
    expect_rev: Option<u64>,
) -> Result<FactoryStage, Reject> {
    let intent = Intent {
        expect_rev,
        op: FactoryOp {
            kind: Kind::Insert,
            pos: [POS.x, POS.y, POS.z],
            item: "copper_ore".into(),
            n,
        },
    };
    let view = host.view();
    let checked = check_in(&view, &intent)?;
    let mut stage = FactoryStage::default();
    apply_in(&view, &mut stage, &checked.plan)?;
    Ok(stage)
}

pub(super) fn ore_in_machine(host: &mut FactoryHost) -> u32 {
    let ore = host
        .state_mut()
        .industry
        .items()
        .id("copper_ore")
        .unwrap()
        .0;
    host.state_mut()
        .industry
        .with_machine(POS, |m| m.input.count(ore))
        .unwrap()
}

#[test]
fn a_commit_moves_goods_into_the_machine_and_bumps_the_revision_once() {
    let reg = registry();
    let mut host = host_with_crusher(&reg, None);
    assert_eq!(host.rev(), 0);
    let stage = insert_stage(&host, 5, Some(0)).unwrap();
    let part = host.part(&stage).expect("非空差量有日志部分");
    assert_eq!(
        (part.name.as_str(), part.pre, part.post),
        ("base:factory", 0, 1)
    );
    assert_eq!(part.stage, Stage::encode(&stage));
    host.commit(&stage).unwrap();
    assert_eq!((host.rev(), ore_in_machine(&mut host)), (1, 5));
    assert!(host.part(&FactoryStage::default()).is_none());
    host.commit(&FactoryStage::default()).unwrap();
    assert_eq!(host.rev(), 1, "空差量不改修订");
    assert!(
        matches!(
            insert_stage(&host, 1, Some(0)),
            Err(Reject::Stale {
                expected: 0,
                actual: 1,
                ..
            })
        ),
        "旧修订的意图被拒"
    );
}

#[test]
fn a_stage_that_no_longer_fits_is_an_error_and_keeps_the_revision() {
    let reg = registry();
    let mut host = host_with_crusher(&reg, None);
    let stage = insert_stage(&host, 5, None).unwrap();
    // 差量指向没有机器的坐标时落不下。
    let bad = FactoryStage::decode(&{
        let mut bytes = Stage::encode(&stage);
        bytes[6] = 99; // 版本 1 字节、条数 4 字节、种类 1 字节之后是 x 坐标的低字节
        bytes
    })
    .unwrap();
    assert!(host.commit(&bad).is_err());
    assert_eq!(host.rev(), 0);
}

#[test]
fn the_revision_is_saved_with_the_domains_and_survives_reopen() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    {
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        let mut host = host_with_crusher(&reg, Some(&mut store));
        let stage = insert_stage(&host, 3, None).unwrap();
        host.commit(&stage).unwrap();
        store.begin_batch();
        host.save(&mut store).unwrap();
        store.flush().unwrap();
    }
    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let mut host = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store)
        .unwrap()
        .expect("factory");
    assert_eq!(host.rev(), 1);
    // 存档里记着含机器的区块，开服后只能取一次。
    assert_eq!(host.take_resume(), vec![ChunkPos::new(0, 0, 0)]);
    assert!(host.take_resume().is_empty());
    host.step(
        &TerrainSnapshot {
            log: Default::default(),
            placements: 0,
            chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), {
                let mut c = Chunk::filled(AIR);
                c.set(POS.local(), reg.lookup("base:crusher").unwrap());
                c
            })]),
        },
        &BTreeMap::from([([0, 0, 0], 1)]),
        0,
    )
    .unwrap();
    assert_eq!(ore_in_machine(&mut host), 3);
}

#[test]
fn a_malformed_revision_domain_refuses_to_open() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    store.begin_batch();
    store
        .write_state(domain::FACTORY_REV_STATE, &[1, 2, 3])
        .unwrap();
    store.flush().unwrap();
    assert!(FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store).is_err());
}

pub(super) fn host_state(factory: Option<FactoryHost>) -> AuthorityState {
    host_state_with(factory, &[])
}

/// 同 [`host_state`]，世界里再多放几个方块（名字 → 位置）。
pub(super) fn host_state_with(
    factory: Option<FactoryHost>,
    extra: &[(&str, BlockPos)],
) -> AuthorityState {
    let reg = registry();
    let names = Arc::new(NameTable::from_registry(&reg));
    // 世界里在 POS 放着粉碎机：崩溃重放前要先按这份地形登记机器。
    let mut chunk = Chunk::filled(AIR);
    chunk.set(POS.local(), reg.lookup("base:crusher").unwrap());
    for (name, at) in extra {
        chunk.set(at.local(), reg.lookup(name).unwrap());
    }
    let mut set = ModuleSet::new();
    set.add(crate::authority::terrain::TerrainModule::new(
        (*names).clone(),
        [(ChunkPos::new(0, 0, 0), chunk)].into(),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names,
        Arc::new(NameTable::from_names(vec!["base:copper_ore".to_owned()])),
        Default::default(),
        Default::default(),
    );
    st.chunk_revs.insert([0, 0, 0], 1);
    st.factory = factory;
    st
}

#[test]
fn replay_redoes_a_logged_stage_once_and_checks_the_revision() {
    let reg = registry();
    let mut logged = host_with_crusher(&reg, None);
    let stage = insert_stage(&logged, 4, None).unwrap();
    let part = logged.part(&stage).unwrap();
    // 崩溃后的宿主：存档里还没有这条记录。
    let mut st = host_state(Some(host_with_crusher(&reg, None)));
    assert_eq!(current_rev(&mut st, &part.name).unwrap(), part.pre);
    redo(&mut st, &part.name, &part.stage, part.post).unwrap();
    assert_eq!(current_rev(&mut st, &part.name).unwrap(), part.post);
    let host = st.factory.as_mut().unwrap();
    assert_eq!(ore_in_machine(host), 4);
    // 修订对不上时报错，不当作成功。
    let mut st = host_state(Some(host_with_crusher(&reg, None)));
    assert!(redo(&mut st, &part.name, &part.stage, part.post + 1).is_err());
    logged.commit(&stage).unwrap();
}

#[test]
fn replay_without_a_factory_line_reports_zero_and_refuses_to_redo() {
    let reg = registry();
    let stage = insert_stage(&host_with_crusher(&reg, None), 1, None).unwrap();
    let mut st = host_state(None);
    assert_eq!(current_rev(&mut st, "base:factory").unwrap(), 0);
    assert!(redo(&mut st, "base:factory", &Stage::encode(&stage), 1).is_err());
}
