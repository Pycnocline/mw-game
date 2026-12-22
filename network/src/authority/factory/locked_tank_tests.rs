//! 服务端液管与储罐窗口、存档须共用同一份储罐。已接线后改变授权也须立即生效。

use super::domain_tests::{plan, registry, POS};
use super::FactoryHost;
use crate::authority::{chests::ChestHost, pack_wire, terrain::TerrainSnapshot};
use mw_factory_host::TankWindow;
use mw_mod_containers::{Access, ContainersStage};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const OWNER: u64 = 7;
const VOLUME: u32 = 6_000;

fn key(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

fn commit(chests: &mut ChestHost, pos: BlockPos, access: &Access, now: u64) {
    let mut stage = ContainersStage::default();
    stage.set_access(key(pos), Some(access.clone()));
    chests.commit(stage, now);
}

fn stock(host: &FactoryHost, chests: &ChestHost) -> (u32, u32, u32) {
    let amount = |p| {
        let bytes = host
            .window_for(key(p), |at| chests.containers.locks.allows(at, OWNER))
            .unwrap();
        let window = TankWindow::decode(&bytes).unwrap();
        assert_eq!(window.cells.len(), 1);
        window.cells[0].amount
    };
    let src = amount(POS);
    let dst = amount(POS.offset([2, 0, 0]));
    let transit = host.state.industry.fluid_pipes().in_transit();
    assert_eq!(src + transit + dst, VOLUME, "两端窗口加在途须守恒");
    (src, transit, dst)
}

#[test]
fn locked_fluid_line_uses_the_window_tanks_and_resumes_from_the_same_stock() {
    let reg = registry();
    let dst = POS.offset([2, 0, 0]);
    let mut chunk = Chunk::filled(AIR);
    let tank = reg.lookup("base:tank").unwrap();
    chunk.set(POS.local(), tank);
    chunk.set(
        POS.offset([1, 0, 0]).local(),
        reg.lookup("base:fluid_pipe_t0").unwrap(),
    );
    chunk.set(dst.local(), tank);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    let step = |host: &mut FactoryHost, chests: &mut ChestHost, now| {
        host.step_chests(&snap, &revs, now, &mut chests.containers)
            .unwrap();
    };
    let items = Arc::new(pack_wire::build(&plan()).unwrap().0);
    let dir = tempfile::tempdir().unwrap();
    let saved = {
        let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
        let mut host = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store)
            .unwrap()
            .unwrap();
        let mut chests = ChestHost::new(items.clone());
        let mut src_lock = Access::placed(OWNER);
        let mut dst_lock = Access::placed(OWNER);
        for (at, lock) in [(POS, &mut src_lock), (dst, &mut dst_lock)] {
            assert!(lock.install(OWNER, true));
            commit(&mut chests, at, lock, 0);
        }
        step(&mut host, &mut chests, 0);
        assert_eq!(host.state.industry.fluid_pipes().run_count(), 1);
        assert!(host
            .window_for(key(POS), |at| chests.containers.locks.allows(at, 8))
            .is_none());
        let fluid = host.state.industry.shop.fluid_id("coolant").unwrap();
        let src = host.state.tanks.tank_at(&host.mirror, POS).unwrap();
        assert_eq!(src.write().unwrap().fill(fluid, VOLUME).unwrap(), VOLUME);
        step(&mut host, &mut chests, 1_000);
        assert_eq!(stock(&host, &chests), (VOLUME, 0, 0));

        // +X 只放行源端，目标的 −X 仍然拒收。接下来所有步骤沿用同一地形修订。
        assert!(src_lock.edit(OWNER, true, 1, true));
        commit(&mut chests, POS, &src_lock, 1_000);
        step(&mut host, &mut chests, 1_500);
        let (_, transit, received) = stock(&host, &chests);
        assert!(transit > 0);
        assert_eq!(received, 0);
        assert!(dst_lock.edit(OWNER, true, 2, true));
        commit(&mut chests, dst, &dst_lock, 1_500);
        step(&mut host, &mut chests, 2_500);
        let amounts = stock(&host, &chests);
        assert!(amounts.0 > 0 && amounts.1 > 0 && amounts.2 > 0);

        store.begin_batch();
        host.save(&mut store).unwrap();
        assert!(chests.stage_save(&mut store).unwrap().is_some());
        store.flush().unwrap();
        amounts
    };

    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let mut chests = ChestHost::load(&mut store, items, &Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store)
        .unwrap()
        .unwrap();
    step(&mut host, &mut chests, 2_500);
    assert_eq!(stock(&host, &chests), saved);
    let mut lock = chests
        .containers
        .locks
        .get(key(dst))
        .unwrap()
        .as_ref()
        .clone();
    assert!(lock.edit(OWNER, true, 2, false));
    commit(&mut chests, dst, &lock, 2_500);
    step(&mut host, &mut chests, 4_500);
    assert_eq!(stock(&host, &chests).2, saved.2, "撤销后旧管线不能再注入");
    assert!(lock.edit(OWNER, true, 2, true));
    commit(&mut chests, dst, &lock, 4_500);
    step(&mut host, &mut chests, 30_000);
    assert_eq!(stock(&host, &chests), (0, 0, VOLUME));
}
