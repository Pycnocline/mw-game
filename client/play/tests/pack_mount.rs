//! 用实际注册和运行回调验证清单顺序，不依靠已排序的模块列表推断执行顺序。

use mw_items::{Catalog, DataError};
use mw_play::{
    resolve_pack_plan, GameplayPack, PackConfig, PackRequirements, VoxelGame, WorldProfile,
    ENGINE_VERSION,
};
use mw_runtime::local::Interval;
use mw_runtime::{PackDep, PackManifest, Stage, StateStore};
use mw_scene::voxel::models::Models;
use mw_world::{Registry, World, WorldEvent};
use std::sync::{Arc, Mutex};

const SOURCE: PackManifest = PackManifest {
    id: "source",
    version: ENGINE_VERSION,
    engine_min: ENGINE_VERSION,
    deps: &[],
    conflicts: &[],
    namespaces: &[],
    domains: &[],
};

const ADDON: PackManifest = PackManifest {
    id: "addon",
    deps: &[PackDep {
        id: "source",
        min_version: ENGINE_VERSION,
    }],
    ..SOURCE
};

type Trace = Arc<Mutex<Vec<(&'static str, &'static str)>>>;

struct Probe {
    runtime: &'static str,
    manifest: Option<PackManifest>,
    log: Trace,
}

impl Probe {
    fn record(&self, kind: &'static str) {
        self.log.lock().unwrap().push((kind, self.runtime));
    }
}

impl GameplayPack for Probe {
    fn id(&self) -> &'static str {
        self.runtime
    }

    fn manifest(&self) -> Option<PackManifest> {
        self.manifest
    }

    fn register_blocks(&self, _: &mut Registry) -> Result<(), String> {
        self.record("blocks");
        Ok(())
    }

    fn register_items(&self, _: &mut Catalog) -> Result<(), DataError> {
        self.record("items");
        Ok(())
    }

    fn load(&mut self, _: u64, _: &mut dyn StateStore) -> Result<(), String> {
        self.record("load");
        Ok(())
    }

    fn step(&mut self, _: Stage, _: &mut World, _: &[WorldEvent], _: Interval) -> bool {
        self.record("step");
        false
    }

    fn save(&mut self, _: &mut dyn StateStore) -> Vec<String> {
        self.record("save");
        Vec::new()
    }
}

fn probe(
    log: &Trace,
    runtime: &'static str,
    manifest: Option<PackManifest>,
) -> Box<dyn GameplayPack> {
    Box::new(Probe {
        runtime,
        manifest,
        log: log.clone(),
    })
}

#[test]
fn duplicate_manifest_or_runtime_id_is_rejected_before_registration() {
    let log = Trace::default();
    for packs in [
        vec![
            probe(&log, "t:a", Some(SOURCE)),
            probe(&log, "t:b", Some(SOURCE)),
        ],
        vec![probe(&log, "t:a", None), probe(&log, "t:a", Some(SOURCE))],
    ] {
        let err = resolve_pack_plan(&PackConfig::with_packs(packs)).unwrap_err();
        assert!(err.contains("重复"), "{err}");
    }
    #[cfg(feature = "farm")]
    {
        let mut cfg = PackConfig::from_flags(false, false, true, false, false);
        cfg.packs.push(mw_play::farm_pack());
        assert!(resolve_pack_plan(&cfg).unwrap_err().contains("重复"));
    }
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn registration_hooks_and_unload_respect_manifest_dependencies() {
    let dir = std::env::temp_dir().join(format!("mw-mount-order-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let log = Trace::default();
    let cfg = PackConfig::with_packs(vec![
        probe(&log, "t:addon", Some(ADDON)),
        probe(&log, "t:source", Some(SOURCE)),
    ]);
    let mut game = VoxelGame::open_with_packs(
        &Models::default(),
        Some(dir.clone()),
        2,
        mw_stream::StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..Default::default()
        },
        WorldProfile::stable(),
        cfg,
    )
    .unwrap();
    assert_eq!(game.pack_plan().ordered, [SOURCE, ADDON]);
    game.frame(&Default::default(), 0.05);
    game.save().unwrap();
    {
        let events = log.lock().unwrap();
        for stage in ["blocks", "items", "load", "step", "save"] {
            let order: Vec<_> = events
                .iter()
                .filter(|(s, _)| *s == stage)
                .map(|(_, id)| *id)
                .collect();
            assert_eq!(order, ["t:source", "t:addon"], "{stage}");
        }
    }
    assert!(!game.unload_pack("t:source"));
    assert_eq!(game.pack_plan().ordered, [SOURCE, ADDON]);
    assert!(game.unload_pack("t:addon"));
    assert_eq!(game.pack_plan().ordered, [SOURCE]);
    assert_eq!(
        game.pack_requirements(),
        &PackRequirements::from_plan(ENGINE_VERSION, game.pack_plan())
    );
    assert_eq!(
        game.profile
            .packs
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["source"]
    );
    assert!(game.saved_packs().version_of("addon").is_some());
    assert!(game.unload_pack("t:source"));
    assert!(game.pack_requirements().required.is_empty());
    drop(game);
    std::fs::remove_dir_all(dir).unwrap();
}
