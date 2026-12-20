//! #937 第 5 步：额外维度的建档、同代存读、玩家所在维度，以及同坐标隔离。
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;
use std::path::{Path, PathBuf};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn deep() -> DimensionId {
    DimensionId::parse("pack:deep").unwrap()
}

fn def(id: &DimensionId) -> DimensionDef {
    DimensionDef {
        id: id.clone(),
        pin: GeneratorPin::default(),
        spawn: None,
    }
}

fn root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-dims-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// 帧推进到 `p` 所在区块载入。时间不走，异步地形只消耗墙钟。
fn settle(game: &mut VoxelGame, p: BlockPos) {
    for _ in 0..3000 {
        game.frame(&Default::default(), 0.0);
        if game.block(p).is_some() && game.stream_is_idle() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块没有载入：{p:?}");
}

fn feet_cell(game: &VoxelGame) -> BlockPos {
    let f = game.player().body.pos.floor().as_ivec3();
    BlockPos::new(f.x, f.y - 2, f.z)
}

fn file_names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn same_coordinates_stay_isolated_across_save_reload_and_the_player_returns_to_her_dimension() {
    let dir = root("iso");
    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    let p = feet_cell(&game);
    settle(&mut game, p);
    let glass = game.registry().lookup("base:glass").unwrap();
    let planks = game.registry().lookup("base:planks").expect("planks");
    let before = game.block(p).unwrap();
    assert!(game.set_block(p, glass).is_some());

    game.create_dimension(def(&deep())).unwrap();
    assert_eq!(game.dimension_ids().len(), 2);
    assert_eq!(game.dimensions().len(), 2);
    assert!(game.dimensions()[0].id.is_main());
    assert_eq!(game.dimensions()[1].id, deep());
    game.switch_dimension(&deep()).unwrap();
    settle(&mut game, p);
    assert_ne!(game.block(p), Some(glass), "另一个维度看不到主维度的改动");
    assert!(game.set_block(p, planks).is_some());
    game.save().unwrap();
    drop(game);

    let names = file_names(&dir);
    assert!(
        names.iter().any(|n| n.starts_with("r.pack-deep.")),
        "额外维度的区域文件带命名空间：{names:?}"
    );
    assert!(names.iter().any(|n| n.starts_with("state.pack-deep.")));

    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    assert_eq!(game.active_dimension(), &deep(), "回到离开时所在的维度");
    assert_eq!(game.dimension_ids().len(), 2);
    settle(&mut game, p);
    assert_eq!(game.block(p), Some(planks));
    game.switch_dimension(&DimensionId::main()).unwrap();
    settle(&mut game, p);
    assert_eq!(game.block(p), Some(glass));
    assert_ne!(before, glass);
    // 在主维度存档后，重开仍在主维度。
    game.save().unwrap();
    drop(game);
    let game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    assert_eq!(game.active_dimension(), &DimensionId::main());
    assert_eq!(game.dimension_ids().len(), 2);
    drop(game);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn single_dimension_saves_never_gain_dimension_records_or_files() {
    let dir = root("single");
    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    let p = feet_cell(&game);
    settle(&mut game, p);
    let glass = game.registry().lookup("base:glass").unwrap();
    game.set_block(p, glass);
    game.save().unwrap();
    game.save().unwrap();
    drop(game);
    assert_eq!(
        std::fs::read_to_string(dir.join("world.txt")).unwrap(),
        "mw-world-save 2\nlayout manifest\n"
    );
    let newest = file_names(&dir)
        .iter()
        .filter_map(|n| {
            n.strip_prefix("save.")?
                .strip_suffix(".manifest")?
                .parse::<u64>()
                .ok()
        })
        .max()
        .unwrap();
    let manifest = format!("save.{newest}.manifest");
    let text = std::fs::read_to_string(dir.join(&manifest)).unwrap();
    assert!(text.starts_with("mw-save-manifest 2\n"), "{text}");
    assert!(!text.contains("dim "), "{text}");
    for n in file_names(&dir) {
        assert!(!n.contains("base-") || n.contains("base-overworld"), "{n}");
        assert!(!n.contains("pack-"), "{n}");
    }
    for n in file_names(&dir)
        .iter()
        .filter(|n| n.starts_with("world.") && n.ends_with(".txt") && *n != "world.txt")
    {
        let meta = std::fs::read_to_string(dir.join(n)).unwrap();
        assert!(
            !meta.contains("dimensions")
                && !meta.contains("dim.")
                && !meta.contains("player.dimension"),
            "{n}: {meta}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn creating_dimensions_rejects_duplicates_and_unsupported_generators() {
    let mut game = VoxelGame::new(937, cfg()).unwrap();
    assert!(game.create_dimension(def(&DimensionId::main())).is_err());
    game.create_dimension(def(&deep())).unwrap();
    assert!(game.create_dimension(def(&deep())).is_err());
    let mut bad = def(&DimensionId::parse("pack:odd").unwrap());
    bad.pin = GeneratorPin::new(9, "standard").unwrap();
    assert!(game.create_dimension(bad).is_err());
    let mut bad = def(&DimensionId::parse("pack:odd").unwrap());
    bad.pin = GeneratorPin::new(1, "nope").unwrap();
    assert!(game.create_dimension(bad).is_err());
    assert_eq!(game.dimension_ids().len(), 2, "失败的创建不留痕迹");
    assert!(game
        .switch_dimension(&DimensionId::parse("pack:odd").unwrap())
        .is_err());
}

#[test]
fn an_aborted_commit_keeps_every_dimension_at_the_previous_generation() {
    let dir = root("abort");
    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    let p = feet_cell(&game);
    settle(&mut game, p);
    let glass = game.registry().lookup("base:glass").unwrap();
    let planks = game.registry().lookup("base:planks").unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    game.create_dimension(def(&deep())).unwrap();
    game.set_block(p, glass);
    game.switch_dimension(&deep()).unwrap();
    settle(&mut game, p);
    game.set_block(p, planks);
    game.save().unwrap();
    let kept = game.with_save_store(|s| s.generation()).unwrap().unwrap();

    // 两个维度都再改，但提交写不进去：清单临时名被目录占住。
    game.set_block(p, stone);
    game.switch_dimension(&DimensionId::main()).unwrap();
    settle(&mut game, p);
    game.set_block(p, stone);
    let blocker = dir.join(format!("save.{}.manifest.tmp", kept + 1));
    std::fs::create_dir(&blocker).unwrap();
    assert!(game.save().is_err());
    assert_eq!(
        game.active_dimension(),
        &DimensionId::main(),
        "失败后维度归位"
    );
    assert_eq!(game.dimension_ids().len(), 2);
    assert_eq!(
        game.with_save_store(|s| s.generation()).unwrap().unwrap(),
        kept
    );

    // 退出时的存档同样写不进去；磁盘上仍是上一代，两个维度同代一致。
    drop(game);
    let mut again = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap_or_else(|e| {
        panic!("上一代应可读：{e}");
    });
    settle(&mut again, p);
    assert_eq!(again.active_dimension(), &deep());
    assert_eq!(again.block(p), Some(planks));
    again.switch_dimension(&DimensionId::main()).unwrap();
    settle(&mut again, p);
    assert_eq!(again.block(p), Some(glass));

    // 排除故障后，在重开的这一局里改动并存档，新一代完整可读。
    std::fs::remove_dir(blocker).unwrap();
    again.set_block(p, stone);
    again.switch_dimension(&deep()).unwrap();
    settle(&mut again, p);
    again.set_block(p, stone);
    again.save().unwrap();
    drop(again);
    let mut after = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    assert_eq!(after.active_dimension(), &deep());
    settle(&mut after, p);
    assert_eq!(after.block(p), Some(stone));
    after.switch_dimension(&DimensionId::main()).unwrap();
    settle(&mut after, p);
    assert_eq!(after.block(p), Some(stone));
    drop(after);
    let _ = std::fs::remove_dir_all(dir);
}
