#![cfg(all(feature = "factory", feature = "vault"))]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{LabelerAction, Mode, Survival, TagLook, VaultFilter, VoxelGame};
use mw_player::{FrameInput, Hit};
use mw_stream::StreamConfig;
use mw_vault::media::Medium;
use mw_world::{BlockPos, BlockRegistry};

fn new_game() -> VoxelGame {
    VoxelGame::new(
        11,
        StreamConfig {
            radius_h: 1,
            radius_v: 1,
            lod: Vec::new(),
            ..StreamConfig::default()
        },
    )
    .unwrap()
}

fn wait_for_player_cell(g: &mut VoxelGame) -> BlockPos {
    let f = g.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(f.x, f.y, f.z);
    for _ in 0..300 {
        if g.block(at).is_some() {
            break;
        }
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    at
}

#[test]
fn disabling_machine_module_degrades_gracefully() {
    let mut g = new_game();
    let at = wait_for_player_cell(&mut g);
    let stone = g.registry().lookup("base:stone").unwrap();
    g.set_block(at, stone);
    g.disable_module(mw_mod_machine::MACHINE_ID).unwrap();

    assert!(g.industry().is_none());
    let mut inv = PlayerInv::new();
    let (items, _) = mw_play::default_items().unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut s);

    let hit = Hit {
        cell: glam::IVec3::new(at.x, at.y, at.z),
        normal: glam::IVec3::Y,
        distance: 1.0,
    };
    let info = g.look_info(Some(hit), true).unwrap();
    assert_eq!(info.lines[1], "base:stone · 来源 base");
}

#[test]
fn disabling_vault_module_degrades_gracefully() {
    let mut g = new_game();
    let at = wait_for_player_cell(&mut g);
    g.disable_module(mw_mod_vault::VAULT_ID).unwrap();

    assert!(g.vault().is_none());
    assert!(g.vault_lines(at, &VaultFilter::default()).is_none());
    assert!(g.vault_put(at, Medium::Item, 1, 10).is_none());
    assert!(g.vault_take(at, Medium::Item, 1, 10, 10).is_none());
    assert_eq!(g.vault_put_item(at, 1, 5), 0);
    assert_eq!(g.vault_take_item(at, 1, 5), 0);

    let mut inv = PlayerInv::new();
    let (items, _) = mw_play::default_items().unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
}

#[test]
fn disabling_logistics_module_degrades_gracefully() {
    let mut g = new_game();
    let at = wait_for_player_cell(&mut g);
    let neighbor = BlockPos::new(at.x + 1, at.y, at.z);
    g.disable_module(mw_mod_logistics::LOGISTICS_ID).unwrap();

    assert!(g.chest_at(at).is_none());
    assert!(g.tank_at(at).is_none());
    assert!(g.tank_column(at).is_empty());
    assert!(!g.set_arrow(at, neighbor));
    assert!(!g.clear_arrow(at));
    assert!(g
        .label(1, TagLook::default(), &LabelerAction::Cell(at))
        .is_none());

    let mut inv = PlayerInv::new();
    let (items, _) = mw_play::default_items().unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
}

#[test]
fn disabling_drops_module_degrades_gracefully() {
    let mut g = new_game();
    let at = wait_for_player_cell(&mut g);
    let (items, _) = mw_play::default_items().unwrap();
    let stone = items.id("stone").unwrap();
    g.disable_module(mw_mod_drops::DROPS_ID).unwrap();

    g.drop_item(
        [at.x as f32, at.y as f32, at.z as f32],
        ItemStack::new(stone, 4),
        64,
        0.0,
    );
    g.throw_stack(ItemStack::new(stone, 2));
    assert!(!g.drop_by_key([at.x as f32, at.y as f32, at.z as f32], "stone", 2));
    assert_eq!(g.loose_items().count(), 0);

    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(stone, 3)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    assert!(!g.throw_held(&mut s, false));
    assert_eq!(s.inv.inv.get(0).unwrap().count, 3);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
}

#[test]
fn industry_tick_guards_non_monotonic_and_overflow_dt() {
    let mut g = new_game();
    let world = mw_world::World::new();
    let ind = g.industry().unwrap();
    let before = ind.now_ms();
    ind.tick(&world, -1.0);
    ind.tick(&world, f32::NAN);
    ind.tick(&world, f32::INFINITY);
    ind.tick(&world, f32::MAX);
    assert_eq!(ind.now_ms(), before);
}
