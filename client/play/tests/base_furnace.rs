//! 底座燃料熔炉验收测试：在默认特性与 `--no-default-features` 下均可运行。

use mw_items::{Grid, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};
use mw_play::{
    fuel_burn_ms, FurnaceStack, Furnaces, Mode, PackConfig, Survival, VoxelGame, FURNACE_FUEL_SLOT,
};
use mw_player::{FrameInput, Hit};
use mw_stream::StreamConfig;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-base-furnace-{tag}-{}-{n}", std::process::id()));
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

fn sandbox(dir: Option<PathBuf>, seed: i64) -> VoxelGame {
    VoxelGame::open_with_packs(
        &Default::default(),
        dir,
        seed,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap()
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

fn step_ms(game: &mut VoxelGame, mut left: u64) {
    while left > 0 {
        let step = left.min(500);
        game.frame(&FrameInput::default(), step as f32 / 1000.0);
        left -= step;
    }
}

fn put(f: &mw_play::SharedFurnace, slot: usize, item: u32, count: u32) {
    f.write().unwrap().set_slot(
        slot,
        Some(FurnaceStack::new(mw_items::ItemId(item), count)),
        64,
    );
}

fn stack(item: u32, count: u32) -> Option<FurnaceStack> {
    Some(FurnaceStack::new(mw_items::ItemId(item), count))
}

#[test]
fn fuel_burn_table_matches_defaults() {
    assert_eq!(fuel_burn_ms("coal"), Some(32_000));
    assert_eq!(fuel_burn_ms("charcoal"), Some(24_000));
    for log in ["log", "log_birch", "log_pine", "log_steam"] {
        assert_eq!(fuel_burn_ms(log), Some(12_000), "{log}");
    }
    assert_eq!(fuel_burn_ms("plank"), Some(6_000));
    assert_eq!(fuel_burn_ms("stick"), Some(2_000));
    assert_eq!(fuel_burn_ms("stone"), None);
}

#[test]
fn smelts_copper_iron_glass_stone_and_charcoal() {
    let cases = [
        ("copper_ore", "copper_ingot", 3_000),
        ("iron_ore", "iron_ingot", 4_000),
        ("sand", "glass", 3_000),
        ("cobble", "stone", 3_000),
        ("log", "charcoal", 4_000),
    ];
    let mut g = sandbox(None, 7);
    let base = settle(&mut g);
    let furnace_block = g.registry().lookup("base:furnace").unwrap();
    let coal = g.items().id("coal").unwrap().0;
    for (i, (in_key, out_key, time_ms)) in cases.iter().enumerate() {
        let pos = base.offset([i as i32, 0, 0]);
        g.set_block(pos, furnace_block).unwrap();
        let in_id = g.items().id(in_key).unwrap().0;
        let out_id = g.items().id(out_key).unwrap().0;
        let f = g.furnace_at(pos).unwrap();
        put(&f, 0, in_id, 1);
        put(&f, FURNACE_FUEL_SLOT, coal, 1);
        step_ms(&mut g, *time_ms);
        let guard = f.read().unwrap();
        assert_eq!(guard.output, stack(out_id, 1), "{in_key} -> {out_key}");
        assert!(guard.inputs[0].is_none());
    }
}

/// 默认配方里没有双输入的熔炉配方，这里用一条自备的核对规则。
#[test]
fn supports_two_input_furnace_recipe() {
    let mut reg = Registry::new();
    let id = reg.register(BlockDef::solid("base:furnace", 0)).unwrap();
    let pos = BlockPos::new(1, 1, 1);
    let mut world = World::new();
    world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
    world.set_block(pos, id);
    let items = ItemRegistry::from_json(
        r#"{"items": [
            {"key": "sand", "name": "沙子", "category": "material", "max_stack": 64, "color": 1},
            {"key": "coal", "name": "煤", "category": "material", "max_stack": 64, "color": 2},
            {"key": "glass", "name": "玻璃", "category": "material", "max_stack": 64, "color": 3}
        ]}"#,
    )
    .unwrap();
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{"recipes": [{"id": "two_inputs", "station": "furnace",
            "inputs": [{"item": "sand", "count": 2}, {"item": "coal", "count": 1}],
            "time_ms": 6000, "energy": 0, "output": {"item": "glass", "count": 1}}]}"#,
    )
    .unwrap();
    let key = |k: &str| items.id(k).unwrap().0;
    let mut furnaces = Furnaces::new(&reg);
    let f = furnaces.furnace_at(&world, pos).unwrap();
    put(&f, 0, key("sand"), 2);
    put(&f, 1, key("coal"), 1);
    put(&f, FURNACE_FUEL_SLOT, key("coal"), 1);
    for _ in 0..12 {
        furnaces.step(&items, &recipes, 500);
    }
    let guard = f.read().unwrap();
    assert_eq!(guard.output, stack(key("glass"), 1));
    assert!(guard.inputs.iter().all(Option::is_none));
}

#[test]
fn pauses_on_fuel_exhaustion_and_resumes_when_refueled() {
    let mut g = sandbox(None, 7);
    let pos = settle(&mut g);
    let id = g.registry().lookup("base:furnace").unwrap();
    g.set_block(pos, id).unwrap();
    let iron_ore = g.items().id("iron_ore").unwrap().0;
    let iron_ingot = g.items().id("iron_ingot").unwrap().0;
    let stick = g.items().id("stick").unwrap().0;
    let f = g.furnace_at(pos).unwrap();
    put(&f, 0, iron_ore, 1);
    put(&f, FURNACE_FUEL_SLOT, stick, 1);
    step_ms(&mut g, 2_500);
    {
        let guard = f.read().unwrap();
        assert_eq!((guard.fuel_left_ms, guard.progress_ms), (0, 2_000));
        assert_eq!(guard.duration_ms, 4_000);
        assert_eq!(guard.active_recipe.as_deref(), Some("smelt_iron"));
        assert!(guard.output.is_none());
    }
    let hit = Hit {
        cell: glam::IVec3::new(pos.x, pos.y, pos.z),
        normal: glam::IVec3::Y,
        distance: 1.0,
    };
    let info = g.look_info(Some(hit), true).unwrap();
    assert!(info.lines.iter().any(|l| l.contains("缺少燃料")));
    put(&f, FURNACE_FUEL_SLOT, stick, 1);
    step_ms(&mut g, 2_000);
    assert_eq!(f.read().unwrap().output, stack(iron_ingot, 1));
}

#[test]
fn breaking_furnace_drops_all_contents() {
    let mut g = sandbox(None, 7);
    let pos = settle(&mut g);
    let id = g.registry().lookup("base:furnace").unwrap();
    g.set_block(pos, id).unwrap();
    let ore = g.items().id("copper_ore").unwrap().0;
    let coal = g.items().id("coal").unwrap().0;
    let ingot = g.items().id("copper_ingot").unwrap().0;
    let f = g.furnace_at(pos).unwrap();
    put(&f, 0, ore, 3);
    put(&f, FURNACE_FUEL_SLOT, coal, 2);
    put(&f, 3, ingot, 1);
    g.set_block(pos, AIR);
    let out = g.frame(&FrameInput::default(), 0.016);
    let mut items: Vec<_> = out.drops.iter().flat_map(|d| d.items.clone()).collect();
    items.sort();
    let mut expected = vec![(ore, 3), (coal, 2), (ingot, 1)];
    expected.sort();
    assert_eq!(items, expected);
    assert!(g.furnaces().peek(pos).is_none());
}

#[test]
fn save_reload_roundtrips_and_missing_domain_loads_empty() {
    let dir = temp_dir("save");
    let (pos, ore) = {
        let mut g = sandbox(Some(dir.clone()), 19);
        let pos = settle(&mut g);
        let id = g.registry().lookup("base:furnace").unwrap();
        g.set_block(pos, id).unwrap();
        let ore = g.items().id("copper_ore").unwrap().0;
        let coal = g.items().id("coal").unwrap().0;
        let f = g.furnace_at(pos).unwrap();
        put(&f, 0, ore, 2);
        put(&f, FURNACE_FUEL_SLOT, coal, 1);
        step_ms(&mut g, 1_000);
        g.save().unwrap();
        (pos, ore)
    };
    {
        use mw_save::{ChunkStore, DirStore, StateStore};
        let store = DirStore::open(&dir, &mw_world::Registry::new()).unwrap();
        assert!(store.domain_file_name("furnaces").is_some());
        drop(store);
        let mut reopened = sandbox(Some(dir.clone()), 99);
        let f = reopened.furnace_at(pos).unwrap();
        let guard = f.read().unwrap();
        assert_eq!(guard.inputs[0].map(|s| (s.item.0, s.count)), Some((ore, 2)));
        assert_eq!((guard.fuel_left_ms, guard.progress_ms), (31_000, 1_000));
        assert_eq!(guard.active_recipe.as_deref(), Some("smelt_copper"));
        drop(guard);
        drop(reopened);
        let mut store = DirStore::open(&dir, &mw_world::Registry::new()).unwrap();
        store.begin_batch();
        store.remove_state("furnaces").unwrap();
        store.flush().unwrap();
    }
    assert!(sandbox(Some(dir.clone()), 99).furnaces().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn right_click_opens_furnace_and_charcoal_crafts_torches() {
    let mut g = sandbox(None, 7);
    let mut grid = Grid::new(2, 2);
    grid.cells.set(
        0,
        Some(ItemStack::new(g.items().id("charcoal").unwrap(), 1)),
    );
    grid.cells
        .set(2, Some(ItemStack::new(g.items().id("stick").unwrap(), 1)));
    let crafted = grid.craft_once(g.recipes()).expect("木炭应能合成火把");
    let key = g.items().get(crafted.item).key.as_str();
    assert_eq!((key, crafted.count), ("torch", 4));

    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    g.frame_with(&look, 0.016, &mut s);
    let mut at = None;
    for _ in 0..400 {
        let out = g.frame_with(&FrameInput::default(), 0.016, &mut s);
        if let Some(h) = out.target {
            let p = BlockPos::new(h.cell.x, h.cell.y, h.cell.z);
            if g.block(p).is_some() {
                at = Some(p);
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let at = at.expect("没有瞄准到方块");
    g.set_block(at, g.registry().lookup("base:furnace").unwrap());
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let out = g.frame_with(&click, 0.016, &mut s);
    assert_eq!(out.furnace, Some(at));
    assert!(out.opened.is_none());
}
