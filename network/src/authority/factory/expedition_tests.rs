//! 废城探险固定地图在服务端：区块按钉选预设生成出来，站点照常点灯、排水、开闸。

use super::FactoryHost;
use crate::authority::{new_world, service::loader::Loader, terrain::TerrainSnapshot};
use mw_packs::expedition as exp;
use mw_packs::expedition::map::{self, DEPOT_AT, LAMPS, LAMP_ON, LOCKER_AT, PUMP_AT};
use mw_packs::expedition::rules::{DRAINAGE, LIGHTING};
use mw_save::DirStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use std::collections::BTreeMap;

/// 建一个钉了固定地图预设的新存档，返回目录与方块表。
fn district_save() -> (tempfile::TempDir, Registry) {
    let fresh = tempfile::tempdir().unwrap();
    new_world::create_world(fresh.path(), 11).unwrap();
    let mut meta = mw_save::read_world_meta(fresh.path()).unwrap();
    let reg = crate::save_read::block_registry(meta.names.names().iter().map(String::as_str));
    let reg = reg.unwrap();
    meta.records.remove("overrides");
    meta.records
        .insert("generator.preset".into(), exp::EXPEDITION_PRESET.into());
    let dir = tempfile::tempdir().unwrap();
    DirStore::create(dir.path(), &reg, meta).unwrap();
    (dir, reg)
}

struct District {
    host: FactoryHost,
    reg: Registry,
    snap: TerrainSnapshot,
    revs: BTreeMap<[i32; 3], u64>,
    now_ms: u64,
}

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

impl District {
    fn open() -> Self {
        let (dir, reg) = district_save();
        let loader = Loader::open(dir.path().to_path_buf()).unwrap();
        let mut chunks: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
        let cells = map::passage().into_iter().map(|c| c.0);
        for p in [DEPOT_AT, LOCKER_AT, PUMP_AT]
            .into_iter()
            .chain(LAMPS)
            .chain(cells)
        {
            let c = at(p).chunk();
            chunks.entry(c).or_insert_with(|| loader.load(c).unwrap());
        }
        let mut store = DirStore::open(dir.path(), &reg).unwrap();
        let manifests = mw_packs::builtin().manifests();
        let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &manifests).unwrap();
        let host = FactoryHost::for_plan(&plan, &reg, (11, 0), &mut store);
        let mut out = Self {
            host: host.unwrap().unwrap(),
            reg,
            revs: chunks.keys().map(|c| ([c.x, c.y, c.z], 1)).collect(),
            snap: TerrainSnapshot {
                log: Default::default(),
                placements: 1,
                chunks,
            },
            now_ms: 0,
        };
        out.run(2);
        out
    }

    fn name(&self, p: [i32; 3]) -> String {
        let id = self.snap.chunks[&at(p).chunk()].get(at(p).local());
        self.reg
            .def(id)
            .map_or_else(String::new, |d| d.name.clone())
    }

    /// 推进 `seconds` 秒，把站点要改的格子写回地形。
    fn run(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.now_ms += 1000;
            self.host.step(&self.snap, &self.revs, self.now_ms).unwrap();
            for (p, id) in self.host.take_looks() {
                let c = p.chunk();
                self.snap.chunks.get_mut(&c).unwrap().set(p.local(), id);
                *self.revs.get_mut(&[c.x, c.y, c.z]).unwrap() += 1;
            }
        }
    }

    fn deliver(&mut self, target: &str, p: [i32; 3], needs: &[(&str, u32)]) {
        let sites = self.host.state_mut().sites.as_mut().unwrap();
        for (item, n) in needs {
            sites
                .command(target, "store", at(p), &format!("{item} {n}"))
                .unwrap();
        }
    }
}

#[test]
fn the_district_lights_up_and_drains_on_the_server() {
    let mut d = District::open();
    assert_eq!(d.name(DEPOT_AT), "base:exp_depot");
    let page = d.host.window_for(LOCKER_AT, |_| true).unwrap();
    let page = mw_packs::SitePage::decode(&page).unwrap();
    assert!(page
        .actions
        .iter()
        .any(|a| mw_packs::parse_take(&a.key).is_some()));

    d.deliver(exp::DEPOT_ID, DEPOT_AT, &LIGHTING);
    d.run(5);
    assert!(LAMPS.iter().all(|&l| d.name(l) == LAMP_ON));

    d.deliver(exp::PUMP_ID, PUMP_AT, &DRAINAGE);
    d.run(600);
    let open = map::passage()
        .into_iter()
        .all(|c| d.snap.chunks[&at(c.0).chunk()].get(at(c.0).local()) == AIR);
    assert!(open, "检修道应已开通");
}
