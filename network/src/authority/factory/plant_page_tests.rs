//! 联机玩家打开厂房终端：服务端用同一份厂房状态回页面，外壳补好后内容随之改变。

use super::domain_tests::{plan, registry};
use super::FactoryHost;
use crate::authority::{chests::ChestHost, pack_wire, terrain::TerrainSnapshot};
use mw_packs::{SitePage, SiteValue};
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 厂房终端，四周两格都在同一区块里。
const AT: BlockPos = BlockPos::new(8, 8, 8);

fn row(host: &FactoryHost, key: &str) -> Option<SiteValue> {
    let bytes = host.window_for([AT.x, AT.y, AT.z], |_| true).unwrap();
    let page = SitePage::decode(&bytes).unwrap();
    assert_eq!(page.kind, "plant");
    let found = page.rows.into_iter().find(|(k, _)| k == key);
    found.map(|(_, value)| value)
}

/// 终端摆在一间 5×5×5 的外壳正中，`gap` 在一面墙上留一格不砌。
fn snapshot(reg: &impl BlockRegistry, gap: bool, placements: u64) -> TerrainSnapshot {
    let wall = reg.lookup("base:plant_wall").unwrap();
    let mut chunk = Chunk::filled(AIR);
    for x in -2..=2_i32 {
        for y in -2..=2_i32 {
            for z in -2..=2_i32 {
                if x.abs() == 2 || y.abs() == 2 || z.abs() == 2 {
                    chunk.set(AT.offset([x, y, z]).local(), wall);
                }
            }
        }
    }
    if gap {
        chunk.set(AT.offset([2, 0, 0]).local(), AIR);
    }
    let terminal = reg.lookup("base:plant_terminal_wafer").unwrap();
    chunk.set(AT.local(), terminal);
    TerrainSnapshot {
        log: Default::default(),
        placements,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    }
}

#[test]
fn a_remote_player_reads_the_same_hall_the_server_runs() {
    let reg = registry();
    let items = Arc::new(pack_wire::build(&plan()).unwrap().0);
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store)
        .unwrap()
        .unwrap();
    let mut chests = ChestHost::new(items);
    let mut step = |host: &mut FactoryHost, gap, rev, now| {
        let snap = snapshot(&reg, gap, rev);
        let revs = BTreeMap::from([([0, 0, 0], rev)]);
        host.step_chests(&snap, &revs, now, &mut chests.containers)
            .unwrap();
    };
    step(&mut host, true, 1, 0);
    // 检测按游戏刻分批做，多走几步等它做完。
    for now in [1_000, 1_100, 1_200] {
        step(&mut host, true, 1, now);
    }
    let state = |host: &FactoryHost| row(host, "plant_state");
    assert_eq!(state(&host), Some(SiteValue::Key("plant_open".into())));

    // 补上那一格：外壳成形，但厂里还没有过滤机组，条件不达标。
    for now in [1_300, 1_400, 1_500] {
        step(&mut host, false, 2, now);
    }
    let closed = Some(SiteValue::Key("plant_conditions".into()));
    assert_eq!(state(&host), closed);
    // 一台过滤机组都没有，能到的洁净度是 0，晶圆厂房要 90。
    let grade = SiteValue::Text("0% / 90%".into());
    assert_eq!(row(&host, "plant_need_grade"), Some(grade));
}

#[test]
fn a_remote_player_reads_where_a_lone_piece_belongs() {
    let reg = registry();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store)
        .unwrap()
        .unwrap();
    let mut chunk = Chunk::filled(AIR);
    let saw = reg.lookup("base:wafer_saw_t5").unwrap();
    chunk.set(AT.local(), saw);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 1,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.sync_world(&snap, &BTreeMap::from([([0, 0, 0], 1)]));
    let bytes = host.window_for([AT.x, AT.y, AT.z], |_| true).unwrap();
    let page = SitePage::decode(&bytes).unwrap();
    assert_eq!(page.kind, "piece");
    let hall = SiteValue::Item("plant_terminal_wafer".into());
    assert!(page.rows.contains(&("piece_hall".into(), hall)));
}
