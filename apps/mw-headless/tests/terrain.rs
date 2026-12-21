//! 用正式二进制、目录存档和命令日志验收旧家、已编辑区块与勘探图层。
use mw_mod_survey::{SurveyModule, SurveySnapshot};
use mw_mod_worldext::{Generators, EXTENDED, LEGACY};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_survey::{SiteKey, SiteKind};
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use mw_worldgen::digest;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "mw-terrain-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn run(&self, log: &str, args: &[&str], ok: bool) -> String {
        fs::write(self.0.join("commands"), log).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_mw-headless"))
            .current_dir(&self.0)
            .args(["--modules", "all", "--log", "commands"])
            .args(args)
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.success(), ok, "{err}");
        if ok {
            String::from_utf8(out.stdout).unwrap()
        } else {
            err
        }
    }
    fn legacy(&self) -> DirStore {
        let gen =
            Generators::for_host(17, Some("0 4 -37\n"), &mw_mod_structure::KILN_BLOCKS).unwrap();
        DirStore::create_legacy(
            self.0.join("old"),
            gen.blocks(),
            WorldMeta {
                seed: 17,
                spawn: Some([4, 84, -37]),
                records: [("overrides".to_string(), "0 4 -37\n".to_string())].into(),
                ..Default::default()
            },
        )
        .unwrap()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn legacy_home_is_imported_only_once_and_spawn_never_moves() {
    let dir = Temp::new();
    dir.legacy();
    let waypoints = dir.0.join("old/waypoints.txt");
    fs::write(&waypoints, "home 11 22 -3\nwp camp\t3 5 7\n").unwrap();
    let disabled = dir.run("", &["--load", "old", "--disable", "base:claims"], true);
    assert!(!disabled.contains("home="));
    let first = dir.run("", &["--load", "old", "--save", "old"], true);
    assert!(
        first.contains("claims revision=1 player=1 home=11,22,-3"),
        "{first}"
    );
    fs::write(&waypoints, "home 100 20 30\nwp camp\t3 5 7\n").unwrap();
    let second = dir.run("", &["--load", "old", "--save", "other"], true);
    assert!(
        second.contains("claims revision=1 player=1 home=11,22,-3"),
        "{second}"
    );
    assert_eq!(
        fs::read(waypoints).unwrap(),
        fs::read(dir.0.join("other/waypoints.txt")).unwrap()
    );
    let changed = dir.run(
        "2 1 1 1 base:claims home_set -3 6 8",
        &["--load", "other", "--save", "other"],
        true,
    );
    assert!(changed.contains("home=-3,6,8"));
    assert_eq!(
        DirStore::open(dir.0.join("other"), &Registry::new())
            .unwrap()
            .meta()
            .spawn,
        Some([4, 84, -37])
    );
    let restored = dir.run("", &["--load", "other"], true);
    assert!(restored.contains("home=-3,6,8"));
    dir.run(
        "",
        &[
            "--load",
            "other",
            "--disable",
            "base:claims",
            "--save",
            "paused",
        ],
        true,
    );
    let resumed = dir.run("", &["--load", "paused"], true);
    assert!(resumed.contains("home=-3,6,8"));
}

#[test]
fn player_edits_outweigh_generated_digest_and_missing_chunks_use_the_saved_version() {
    let dir = Temp::new();
    let mut store = dir.legacy();
    let gen = Generators::for_host(17, Some("0 4 -37\n"), &mw_mod_structure::KILN_BLOCKS).unwrap();
    let edited = Chunk::filled(gen.blocks().lookup("base:kiln_port").unwrap());
    let pos = ChunkPos::new(-1, 3, 0);
    let far = ChunkPos::new(87, -2, 19);
    store.put(pos, &edited);
    store.put(far, &Chunk::filled(BlockId(5)));
    store.flush().unwrap();
    let old = dir.run(
        "0 1 1 0 base:worldext generate home -1 3 0",
        &["--load", "old", "--save", "copy"],
        true,
    );
    assert!(
        old.contains(&format!(
            "terrain version=1 region=home chunk=-1,3,0 digest={:016x}",
            digest(&edited)
        )),
        "{old}"
    );
    let mut copy = DirStore::open(dir.0.join("copy"), gen.blocks()).unwrap();
    assert_eq!(
        copy.read_checked(far).unwrap().unwrap().uniform(),
        Some(BlockId(5))
    );
    let edit2 = Chunk::filled(AIR);
    copy.put(pos, &edit2);
    copy.flush().unwrap();
    let changed = dir.run("", &["--load", "copy"], true);
    assert!(changed.contains(&format!("digest={:016x}", digest(&edit2))));
    let new = dir.run(
        "1 1 2 1 base:worldext generate home 0 3 0",
        &["--load", "copy", "--threads", "8"],
        true,
    );
    let expected = gen
        .region(LEGACY, "home")
        .unwrap()
        .chunk(ChunkPos::new(0, 3, 0));
    assert!(
        new.contains(&format!(
            "terrain version=1 region=home chunk=0,3,0 digest={:016x}",
            digest(&expected)
        )),
        "{new}"
    );
    dir.run("1 1 2 1 base:worldext open 2", &["--load", "copy"], false);
    let log = "0 1 3 0 base:worldext generate home 0 3 0";
    let fresh = dir.run(log, &["--seed", "17", "--save", "new"], true);
    // 新档与桌面一致：设备排在后期方块之前，期望值要用同一份登记表。
    let gen = Generators::for_host(17, None, &mw_mod_structure::KILN_BLOCKS).unwrap();
    let extended = gen
        .region(EXTENDED, "home")
        .unwrap()
        .chunk(ChunkPos::new(0, 3, 0));
    assert!(fresh.contains(&format!(
        "terrain version=2 region=home chunk=0,3,0 digest={:016x}",
        digest(&extended)
    )));
    assert_eq!(
        fresh,
        dir.run(log, &["--seed", "17", "--threads", "8"], true)
    );
    let reload = dir.run("", &["--load", "new"], true);
    assert!(reload.contains("terrain version=2"));
}

fn loaded_survey(path: &Path) -> SurveySnapshot {
    let mut store = DirStore::open(path, &Registry::new()).unwrap();
    let mut world = ModuleSet::new()
        .add(SurveyModule::default())
        .build(WorldConfig::default())
        .unwrap();
    world.load(&mut store).unwrap();
    world.snapshot::<SurveySnapshot>().unwrap().1.clone()
}

#[test]
fn survey_reads_seeded_deposits_real_draws_and_player_edits() {
    let dir = Temp::new();
    let log="0 1 1 0 base:fluidfield field_add 0 0 water 1000 100\n0 1 2 1 base:fluidfield draw 0 0\n0 1 3 0 base:survey scan 3 0 0 0\n0 1 3 0 base:survey scan 3 0 0 0";
    let out = dir.run(log, &["--seed", "17", "--save", "scan"], true);
    assert!(
        out.contains("survey revision=1 player=1 deposits=3"),
        "{out}"
    );
    assert_eq!(out, dir.run(log, &["--seed", "17", "--threads", "8"], true));
    let path = dir.0.join("scan");
    let projection = loaded_survey(&path);
    let field = SiteKey {
        kind: SiteKind::FluidField,
        pos: [0, 0, 0],
    };
    assert_eq!(
        projection
            .project(1, field)
            .unwrap()
            .reading
            .unwrap()
            .remaining,
        900
    );
    let deposit = projection.extractors(1)[0];
    let entry = projection.project(1, deposit).unwrap();
    assert!(entry.reading.unwrap().remaining > 0);
    let [x, y, z] = deposit.pos.map(|c| (c as i32).div_euclid(16));
    let gen = Generators::new(17).unwrap();
    let mut store = DirStore::open(&path, gen.blocks()).unwrap();
    for cx in x - 1..=x + 1 {
        for cy in y - 1..=y + 1 {
            for cz in z - 1..=z + 1 {
                store.put(ChunkPos::new(cx, cy, cz), &Chunk::filled(AIR));
            }
        }
    }
    store.flush().unwrap();
    dir.run(
        "1 1 4 1 base:survey scan 3 0 0 0",
        &["--load", "scan", "--save", "scan"],
        true,
    );
    let drained = loaded_survey(&path)
        .project(1, deposit)
        .unwrap()
        .reading
        .unwrap();
    assert_eq!((drained.at_ms, drained.remaining), (50, 0));
}

#[test]
fn malformed_legacy_files_are_not_silently_replaced() {
    let dir = Temp::new();
    dir.legacy();
    let file = dir.0.join("old/waypoints.txt");
    fs::write(&file, "home x 2 3").unwrap();
    assert!(dir.run("", &["--load", "old"], false).contains("坐标损坏"));
    fs::remove_file(file).unwrap();
    let region = dir.0.join("old/r.0.0.0.mwr");
    fs::write(&region, b"bad region").unwrap();
    let err = dir.run(
        "0 1 1 0 base:worldext generate home 0 0 0",
        &["--load", "old", "--save", "old"],
        false,
    );
    assert!(err.contains("区域文件"), "{err}");
    assert_eq!(fs::read(region).unwrap(), b"bad region");
}
