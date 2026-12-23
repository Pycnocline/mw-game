//! 联机玩家右键发电站控制台和港口调度台：服务端按镜像世界认出它们，回各自的页面。

use super::domain_tests::{plan, registry};
use super::FactoryHost;
use crate::authority::{chests::ChestHost, pack_wire, terrain::TerrainSnapshot};
use mw_packs::{SitePage, SiteValue};
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

const DESK: BlockPos = BlockPos::new(8, 8, 8);

/// 只在 [`DESK`] 放了一个 `block` 的服务端。
fn host_with(block: &str) -> FactoryHost {
    let reg = registry();
    let items = Arc::new(pack_wire::build(&plan()).unwrap().0);
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan(), &reg, (1, 0), &mut store)
        .unwrap()
        .unwrap();
    let mut chests = ChestHost::new(items);
    let mut chunk = Chunk::filled(AIR);
    chunk.set(DESK.local(), reg.lookup(block).unwrap());
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 1,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.step_chests(&snap, &revs, 0, &mut chests.containers)
        .unwrap();

    host
}

#[test]
fn a_remote_player_opens_the_dock_office_and_sees_its_route_buttons() {
    let host = host_with("base:dock_office_t4");
    let page = SitePage::decode(&host.window_for([8, 8, 8], |_| true).unwrap()).unwrap();
    assert_eq!(page.kind, "dock");
    let state = SiteValue::Key("dock_no_route".into());
    assert_eq!(page.rows[0], ("dock_state".into(), state));
    let keys: Vec<_> = page.actions.iter().map(|a| &*a.key).collect();
    assert_eq!(keys, ["lane:1", "lane:10"]);
    assert!(mw_packs::has_site_page("base:dock_office_t4"));
}

#[test]
fn a_remote_player_opens_the_console_and_only_the_console() {
    let host = host_with("base:control_console");
    let bytes = host.window_for([8, 8, 8], |_| true).unwrap();
    let page = SitePage::decode(&bytes).unwrap();
    assert_eq!(page.kind, "station");
    let none = SiteValue::Key("station_none".into());
    assert_eq!(page.rows, [("station_state".into(), none)]);
    assert!(host.window_for([8, 9, 8], |_| true).is_none());
    assert!(mw_packs::has_site_page("base:control_console"));
}
