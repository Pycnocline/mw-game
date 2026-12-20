//! 纯沙盒闭环、空玩法包热装卸与默认特性同种子一致性验收测试。
//! 本文件在 `--no-default-features` 与默认特性下均参与编译与执行。

use mw_items::{Grid, ItemRegistry, ItemStack, RecipeRegistry};
use mw_play::{ChestStack, GameplayPack, PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-accept-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn settle(game: &mut VoxelGame) -> BlockPos {
    for _ in 0..300 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = game.player().body.pos;
    BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    )
}

fn craft_once(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    dim: usize,
    cells: &[(usize, &str)],
) -> ItemStack {
    let mut grid = Grid::new(dim, dim);
    for &(slot, key) in cells {
        let id = items.id(key).unwrap_or_else(|| panic!("缺少物品 {key}"));
        grid.cells.set(slot, Some(ItemStack::new(id, 1)));
    }
    assert!(grid.find(recipes).is_some(), "应匹配配方");
    grid.craft_once(recipes).expect("应合成出产物")
}

/// 纯沙盒存档应有的全部状态域：底座自己的，不含任何工厂或库网域。
const BASE_DOMAINS: [&str; 9] = [
    "actor_clock",
    "actor_names",
    "actors",
    "base_physics",
    "chests",
    "drops",
    "environment",
    "furnaces",
    "runtime_local",
];

fn state_files(dir: &Path) -> Vec<String> {
    let store = mw_save::generation::GenStore::open(
        mw_save::generation::DirIo::open_readonly(dir).unwrap(),
    )
    .unwrap();
    store
        .manifest()
        .map(|m| m.domains.keys().cloned().collect())
        .unwrap_or_default()
}

#[test]
fn sandbox_lifecycle_mines_crafts_builds_chests_and_reloads_save() {
    let dir = temp_dir("sandbox");
    let (planks_pos, bench_pos, chest_pos, planks_id, bench_id, chest_id, pick_item, stick_item) = {
        let mut game = VoxelGame::open_with_packs(
            &Default::default(),
            Some(dir.clone()),
            2026,
            cfg(),
            Default::default(),
            PackConfig::sandbox_only(),
        )
        .unwrap();
        let base = settle(&mut game);
        let items = game.items();
        let recipes = game.recipes();

        // 2x2 随身合成：原木 -> 木板 -> 木棒 + 工作台。
        let planks = craft_once(items, recipes, 2, &[(0, "log")]);
        assert_eq!(
            (items.get(planks.item).key.as_str(), planks.count),
            ("plank", 4)
        );
        let sticks = craft_once(items, recipes, 2, &[(0, "plank"), (2, "plank")]);
        assert_eq!(
            (items.get(sticks.item).key.as_str(), sticks.count),
            ("stick", 4)
        );
        let bench = craft_once(
            items,
            recipes,
            2,
            &[(0, "plank"), (1, "plank"), (2, "plank"), (3, "plank")],
        );
        assert_eq!(items.get(bench.item).key, "workbench");

        // 3x3 工作台合成：木镐 + 普通储物箱。
        let pick = craft_once(
            items,
            recipes,
            3,
            &[
                (0, "plank"),
                (1, "plank"),
                (2, "plank"),
                (4, "stick"),
                (7, "stick"),
            ],
        );
        assert_eq!(items.get(pick.item).key, "wooden_pick");
        let benches = [0, 1, 2, 3, 5, 6, 7, 8].map(|s| (s, "plank"));
        let chest_item = craft_once(items, recipes, 3, &benches);
        assert_eq!(items.get(chest_item.item).key, "chest");
        let (pick_item, stick_item) = (pick.item.0, sticks.item.0);

        let planks_id = game.registry().lookup("base:planks").unwrap();
        let bench_id = game.registry().lookup("base:workbench").unwrap();
        let chest_id = game.registry().lookup("base:chest").unwrap();
        let (p0, p1, p2) = (base, base.offset([1, 0, 0]), base.offset([2, 0, 0]));
        game.set_block(p0, planks_id).unwrap();
        game.set_block(p1, bench_id).unwrap();
        game.set_block(p2, chest_id).unwrap();
        let chest = game.chest_at(p2).expect("底座箱子应可打开");
        chest
            .write()
            .unwrap()
            .give(ChestStack::new(mw_items::ItemId(pick_item), 1));
        chest
            .write()
            .unwrap()
            .give(ChestStack::new(mw_items::ItemId(stick_item), 4));
        game.save().unwrap();
        (
            p0, p1, p2, planks_id, bench_id, chest_id, pick_item, stick_item,
        )
    };

    assert_eq!(
        state_files(&dir),
        BASE_DOMAINS,
        "纯沙盒存档不应产生任何工厂或库网状态域"
    );

    let mut reopened = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.clone()),
        999,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    settle(&mut reopened);
    assert_eq!(reopened.block(planks_pos), Some(planks_id));
    assert_eq!(reopened.block(bench_pos), Some(bench_id));
    assert_eq!(reopened.block(chest_pos), Some(chest_id));
    let chest = reopened.chest_at(chest_pos).expect("重开后箱子仍在");
    let guard = chest.read().unwrap();
    assert_eq!(guard.count_of(pick_item), 1);
    assert_eq!(guard.count_of(stick_item), 4);
    drop(guard);
    let _ = std::fs::remove_dir_all(&dir);
}

struct EmptyPack;

impl GameplayPack for EmptyPack {
    fn id(&self) -> &'static str {
        "test:empty"
    }
}

#[test]
fn empty_gameplay_pack_loads_steps_saves_and_unloads_cleanly() {
    let dir = temp_dir("empty-pack");
    let (at, stone_id, stone_item) = {
        let mut game = VoxelGame::open_with_packs(
            &Default::default(),
            Some(dir.clone()),
            7,
            cfg(),
            Default::default(),
            PackConfig::with_packs(vec![Box::new(EmptyPack)]),
        )
        .unwrap();
        let at = settle(&mut game);
        let stone_id = game.registry().lookup("base:stone").unwrap();
        let chest_id = game.registry().lookup("base:chest").unwrap();
        let stone_item = game.items().id("stone").unwrap().0;
        game.set_block(at, stone_id).unwrap();
        game.set_block(at.offset([1, 0, 0]), chest_id).unwrap();
        game.chest_at(at.offset([1, 0, 0]))
            .unwrap()
            .write()
            .unwrap()
            .give(ChestStack::new(mw_items::ItemId(stone_item), 9));
        game.save().unwrap();
        assert!(game.unload_pack("test:empty"));
        assert!(!game.unload_pack("test:empty"));
        game.frame(&FrameInput::default(), 0.016);
        game.save().unwrap();
        (at, stone_id, stone_item)
    };

    let meta = mw_save::read_world_meta(&dir).unwrap();
    assert!(
        !meta.names.names().iter().any(|n| n.starts_with("test:")),
        "空包不应污染方块名称表"
    );
    assert_eq!(state_files(&dir), BASE_DOMAINS, "空包不应污染存档域");

    let mut reopened = VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.clone()),
        7,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    settle(&mut reopened);
    assert_eq!(reopened.block(at), Some(stone_id));
    assert_eq!(
        reopened
            .chest_at(at.offset([1, 0, 0]))
            .unwrap()
            .read()
            .unwrap()
            .count_of(stone_item),
        9
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(all(feature = "factory", feature = "vault"))]
#[test]
fn default_features_preserve_deterministic_seed_behavior() {
    let mut a = VoxelGame::new(7, cfg()).unwrap();
    let mut b = VoxelGame::new(7, cfg()).unwrap();
    let (farm, husb, comb) = (
        cfg!(feature = "farm"),
        cfg!(feature = "husbandry"),
        cfg!(feature = "combat"),
    );
    // 物品：旧表 356，分片 507+13（含洁净车间）加机器壳 225+6 加物流方块 29；
    // 配方：旧表 264，分片徒手 30、机器 251，机器壳暂定合成 225+6，冶炼线暂定机器配方 5（洗选 2、分离 1、熔炼 2），洁净车间配方 8；分片接在玩法包之后。
    assert_eq!(
        a.items().len(),
        356 + 780 + 3 * usize::from(farm) + 5 * usize::from(husb) + 3 * usize::from(comb)
    );
    let packs = 2 * usize::from(farm) + 3 * usize::from(husb) + 2 * usize::from(comb);
    let expected_recipes = 264 + 30 + 251 + (225 + 6) + 5 + 8 + packs;
    assert_eq!(a.recipes().all().len(), expected_recipes);
    assert_eq!(a.registry().len(), b.registry().len());
    assert_eq!(a.player().body.pos, b.player().body.pos);
    let pa = settle(&mut a);
    let pb = settle(&mut b);
    assert_eq!(pa, pb);
    assert_eq!(
        a.block(pa.offset([0, -4, 0])),
        b.block(pb.offset([0, -4, 0]))
    );
    assert!(a.industry().is_some());
    assert!(a.vault().is_some());

    let mut sandbox = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    assert!(sandbox.industry().is_none());
    assert!(sandbox.vault().is_none());
    assert!(sandbox.conduits().is_none());
}
