//! 单机植物生长闭环测试：树苗多阶段/暗室暂停/堆肥成树、仙人掌向上生长与上限、作物暗室暂停与火把补光。

#![cfg(feature = "farm")]

use mw_items::{Catalog, ItemStack, PlayerInv};
use mw_play::{
    farm_pack, Mode, PackConfig, Survival, VoxelGame, CROP_STAGE_BLOCKS, FARMLAND_BLOCK,
    SEED_WHEAT, WOODEN_HOE,
};
use mw_player::{FrameInput, Hit};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn settle(game: &mut VoxelGame) {
    for _ in 0..200 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn aim_at(game: &mut VoxelGame, target: BlockPos) {
    let eye = game.player().body.pos.as_vec3() + glam::Vec3::Y * game.player().cfg.eye_height;
    let dir = (glam::Vec3::new(
        target.x as f32 + 0.5,
        target.y as f32 + 0.5,
        target.z as f32 + 0.5,
    ) - eye)
        .normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

fn build_farm_items() -> mw_items::ItemRegistry {
    let mut cat = Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(mw_mod_farm::host::FARM_ITEMS_JSON, r#"{"recipes":[]}"#)
        .unwrap();
    cat.build().unwrap().0
}

fn open_game(seed: i64) -> (VoxelGame, mw_items::ItemRegistry, BlockPos) {
    let items = build_farm_items();
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        seed,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![farm_pack()]),
    )
    .unwrap();
    settle(&mut g);
    let feet = g.player().body.pos;
    let base = BlockPos::new(
        feet.x.floor() as i32 + 2,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    );
    for dx in -1..=3 {
        for dz in -2..=2 {
            for dy in 0..=10 {
                let _ = g.set_block(base.offset([dx, dy, dz]), AIR);
            }
        }
    }
    (g, items, base)
}

fn use_slot(
    g: &mut VoxelGame,
    inv: &mut PlayerInv,
    items: &mw_items::ItemRegistry,
    slot: usize,
    target: BlockPos,
) {
    aim_at(g, target);
    let mut s = Survival {
        inv,
        items,
        mode: Mode::Survival,
    };
    g.frame_with(
        &FrameInput {
            slot_key: Some(slot),
            use_pressed: true,
            ..FrameInput::default()
        },
        0.016,
        &mut s,
    );
}

fn hit_at(pos: BlockPos) -> Hit {
    Hit {
        cell: glam::IVec3::new(pos.x, pos.y, pos.z),
        normal: glam::IVec3::Y,
        distance: 2.0,
    }
}

#[test]
fn sapling_pauses_in_dark_and_grows_into_tree_with_compost() {
    let (mut g, items, base) = open_game(101);
    let dirt = g.registry().lookup("base:dirt").unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    let sapling = g.registry().lookup("base:sapling_oak").unwrap();
    let log = g.registry().lookup("base:log").unwrap();
    let sap_pos = base.offset([0, 1, 0]);
    g.set_block(base, dirt).unwrap();
    g.set_block(sap_pos.offset([0, 2, 0]), stone).unwrap();

    let sap_item = g.items().id("sapling_oak").unwrap();
    let compost_item = g.items().id("compost").unwrap();
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(sap_item, 1)));
    inv.inv.set(1, Some(ItemStack::new(compost_item, 32)));

    // 1. 种植树苗：暗室中应暂停且提示光照不足，此时堆肥不消耗。
    use_slot(&mut g, &mut inv, &items, 0, base);
    assert_eq!(g.block(sap_pos), Some(sapling));
    g.frame(&FrameInput::default(), 0.5);
    let dark_info = g.look_info(Some(hit_at(sap_pos)), true).unwrap();
    assert!(
        dark_info.lines.iter().any(|l| l.contains("光照不足")),
        "dark sapling should report missing light: {:?}",
        dark_info.lines
    );
    let before = inv.inv.get(1).unwrap().count;
    use_slot(&mut g, &mut inv, &items, 1, sap_pos);
    assert_eq!(inv.inv.get(1).unwrap().count, before);

    // 2. 移除头顶遮挡后恢复露天生长，并展示阶段与堆肥提示。
    g.set_block(sap_pos.offset([0, 2, 0]), AIR).unwrap();
    g.frame(&FrameInput::default(), 0.5);
    let lit_info = g.look_info(Some(hit_at(sap_pos)), true).unwrap();
    assert!(
        lit_info.lines.iter().any(|l| l.contains("成长阶段")),
        "lit sapling should show stage: {:?}",
        lit_info.lines
    );
    assert!(
        lit_info.lines.iter().any(|l| l.contains("堆肥")),
        "lit sapling should show compost hint: {:?}",
        lit_info.lines
    );

    // 3. 连续施用堆肥直到长成橡树原木。
    let mut used = false;
    for _ in 0..24 {
        if g.block(sap_pos) == Some(log) {
            break;
        }
        let prev = inv.inv.get(1).map_or(0, |s| s.count);
        use_slot(&mut g, &mut inv, &items, 1, sap_pos);
        if inv.inv.get(1).map_or(0, |s| s.count) < prev {
            used = true;
        }
        g.frame(&FrameInput::default(), 0.5);
    }
    assert!(used, "compost should be consumed on lit sapling");
    assert_eq!(g.block(sap_pos), Some(log), "sapling should grow into log");
}

#[test]
fn cactus_plants_grows_upward_and_stops_at_max_height() {
    let (mut g, items, base) = open_game(102);
    let sand = g.registry().lookup("base:sand").unwrap();
    let cactus = g.registry().lookup("base:cactus").unwrap();
    let root = base.offset([0, 1, 0]);
    g.set_block(base, sand).unwrap();

    let cactus_item = g.items().id("cactus").unwrap();
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(cactus_item, 2)));

    // 1. 沙地上种植仙人掌并扣 1 个物品。
    use_slot(&mut g, &mut inv, &items, 0, base);
    assert_eq!(g.block(root), Some(cactus));
    assert_eq!(inv.inv.get(0).map(|s| s.count), Some(1));
    let info = g.look_info(Some(hit_at(root)), true).unwrap();
    assert!(
        info.lines.iter().any(|l| l.contains("目标高度")),
        "fresh cactus should report target height: {:?}",
        info.lines
    );

    // 2. 推进足够长时间（4 节上限 × 78s ≈ 312s），验证向上生长至 2..=4 格并停止跟踪。
    for _ in 0..700 {
        g.frame(&FrameInput::default(), 0.55);
    }
    let mut height = 0;
    for dy in 0..6 {
        if g.block(root.offset([0, dy, 0])) == Some(cactus) {
            height += 1;
        } else {
            break;
        }
    }
    assert!(
        (2..=4).contains(&height),
        "cactus should grow to height 2..=4, got {height}"
    );
    let done_info = g.look_info(Some(hit_at(root)), true).unwrap();
    assert!(
        done_info.lines.iter().any(|l| l.contains("上限")),
        "mature cactus should report max height reached: {:?}",
        done_info.lines
    );
}

#[test]
fn crop_pauses_in_dark_room_and_resumes_with_torch() {
    let (mut g, items, base) = open_game(103);
    let dirt = g.registry().lookup("base:dirt").unwrap();
    let water = g
        .registry()
        .lookup("base:water")
        .or_else(|| g.registry().lookup("base:water_source"))
        .unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    let torch = g.registry().lookup("base:torch_floor").unwrap();
    let farmland = g.registry().lookup(FARMLAND_BLOCK).unwrap();
    let crop_s1 = g.registry().lookup(CROP_STAGE_BLOCKS[0]).unwrap();
    let crop_pos = base.offset([0, 1, 0]);

    g.set_block(base, dirt).unwrap();
    g.set_block(base.offset([1, 0, 0]), water).unwrap();
    // 顶部放不透明石块挡住露天光。
    g.set_block(crop_pos.offset([0, 2, 0]), stone).unwrap();

    let hoe = g.items().id(WOODEN_HOE).unwrap();
    let seed = g.items().id(SEED_WHEAT).unwrap();
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(hoe, 1)));
    inv.inv.set(1, Some(ItemStack::new(seed, 4)));

    use_slot(&mut g, &mut inv, &items, 0, base);
    assert_eq!(g.block(base), Some(farmland));
    use_slot(&mut g, &mut inv, &items, 1, base);
    assert_eq!(g.block(crop_pos), Some(crop_s1));

    // 暗室内推进 > 20s，应暂停在光照不足，且仍停留在阶段 1。
    for _ in 0..45 {
        g.frame(&FrameInput::default(), 0.5);
    }
    let dark_info = g.look_info(Some(hit_at(crop_pos)), true).unwrap();
    assert!(
        dark_info.lines.iter().any(|l| l.contains("光照不足")),
        "dark crop should pause for missing light: {:?}",
        dark_info.lines
    );
    assert_eq!(g.block(crop_pos), Some(crop_s1));

    // 旁侧放置火把（下方垫石块支撑；距作物 2 格，发光 14 - 2 = 12 >= 7）恢复光照。
    let torch_pos = crop_pos.offset([2, 0, 0]);
    g.set_block(base.offset([2, 0, 0]), stone).unwrap();
    g.set_block(torch_pos, torch).unwrap();
    for _ in 0..20 {
        g.frame(&FrameInput::default(), 0.5);
    }
    assert_eq!(g.block(torch_pos), Some(torch), "torch must stay supported");
    let lit_info = g.look_info(Some(hit_at(crop_pos)), true).unwrap();
    assert!(
        !lit_info.lines.iter().any(|l| l.contains("光照不足")),
        "torch should restore crop growth: {:?}",
        lit_info.lines
    );
}
