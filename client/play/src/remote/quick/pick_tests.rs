//! 右键与按住扫过时记下的意图：从点击到命令走一遍。

use super::super::open::WindowAsk;
use super::super::tests::remote;
use super::super::RemoteCmd;
use super::*;
use crate::survival::Mode;
use crate::survival::Survival;
use crate::VoxelGame;
use glam::IVec3;
use mw_factory_host::WindowState;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_player::{FrameInput, FrameOutput, Hit, UseAction, WorldView};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

const MACHINE: BlockPos = BlockPos::new(2, 3, 3);
const DIRT: BlockPos = BlockPos::new(8, 3, 8);

fn game() -> VoxelGame {
    let mut game = remote();
    let mut chunk = Chunk::default();
    let id = |name: &str| game.registry.lookup(name).unwrap();
    chunk.set(MACHINE.local(), id("base:crusher"));
    let dirt = id("base:dirt");
    for dx in -1..=1 {
        for dz in -1..=1 {
            chunk.set(DIRT.offset([dx, 0, dz]).local(), dirt);
        }
    }
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    game
}

fn catalog() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"copper_ore","name":"铜矿","category":"block"},
            {"key":"wooden_hoe","name":"木锄","category":"tool"}
        ]}"#,
    )
    .unwrap()
}

fn window() -> Vec<u8> {
    MachineWindow {
        rev: 1,
        state: WindowState::Idle,
        reason: 0,
        reason_item: String::new(),
        missing: vec![],
        progress: (0, 0),
        energy: 0,
        inputs: vec![],
        outputs: vec![("copper_ore".into(), 2)],
        generator: None,
        recipes: vec![],
        choice: None,
        valve: None,
        meter: None,
        outages: None,
        pumped: None,
        faces: 0,
        tanks: Vec::new(),
    }
    .encode()
}

fn aim(game: &mut VoxelGame, input: &FrameInput, at: BlockPos, used: bool) -> FrameOutput {
    let view = WorldView::new(game.dim.streamer.world(), &*game.registry);
    let mut out = game.player.update(&view, input, 0.0);
    let cell = IVec3::new(at.x, at.y, at.z);
    out.target = Some(Hit {
        cell,
        normal: IVec3::Y,
        distance: 1.0,
    });
    out.action = used.then_some(UseAction::Use(cell));
    out
}

fn press(sneak: bool) -> FrameInput {
    let mut input = FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    };
    input.movement.sneak = sneak;
    input
}

fn click(game: &mut VoxelGame, input: FrameInput, inv: &mut PlayerInv, used: bool) -> WindowAsk {
    let items = catalog();
    let s = Survival {
        inv,
        items: &items,
        mode: Mode::Survival,
    };
    let out = aim(game, &input, MACHINE, used);
    let mut ask = game.pick_remote_window(out.action);
    game.pick_remote_quick(&input, &out, Some(&s), &mut ask);
    ask
}

#[test]
fn sneak_click_with_an_empty_hand_takes_without_opening() {
    let mut game = game();
    let mut inv = PlayerInv::new();
    let ask = click(&mut game, press(true), &mut inv, false);
    assert_eq!(ask.opened, Some(MACHINE));
    let QuickReply::Done { cmds, .. } = game.remote_quick(MACHINE, Some(&window())) else {
        panic!("开了窗");
    };
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].kind, Kind::Take.code());
    // 意图只用一次。
    assert_eq!(
        game.remote_quick(MACHINE, Some(&window())),
        QuickReply::Open
    );
}

#[test]
fn a_plain_click_with_an_empty_hand_still_opens_the_window() {
    let mut game = game();
    let mut inv = PlayerInv::new();
    let ask = click(&mut game, press(false), &mut inv, true);
    assert_eq!(ask.opened, Some(MACHINE));
    assert_eq!(
        game.remote_quick(MACHINE, Some(&window())),
        QuickReply::Open
    );
}

#[test]
fn holding_over_a_new_machine_asks_once() {
    let mut game = game();
    let mut inv = PlayerInv::new();
    let mut hold = press(true);
    hold.use_pressed = false;
    assert_eq!(
        click(&mut game, hold, &mut inv, false).opened,
        Some(MACHINE)
    );
    assert_eq!(click(&mut game, hold, &mut inv, false).opened, None);
}

#[test]
fn hoeing_while_sneaking_covers_three_by_three() {
    let mut game = game();
    let items = catalog();
    let mut inv = PlayerInv::new();
    let hoe = items.id("wooden_hoe").unwrap();
    inv.inv.set(0, Some(ItemStack::new(hoe, 1)));
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let input = press(true);
    let mut out = aim(&mut game, &input, DIRT, false);
    assert!(game.pick_remote_farm(&input, &mut out, Some(&s)));
    let cmds = game.remote_use_cmds();
    let center = |c: &&RemoteCmd| matches!(c, RemoteCmd::ToolUse { pos: [8, 3, 8] });
    assert_eq!(cmds.iter().filter(center).count(), 1);
    let around = |c: &&RemoteCmd| matches!(c, RemoteCmd::FarmSweep { .. });
    assert_eq!(cmds.iter().filter(around).count(), 8);
}

#[test]
fn a_higher_tier_in_hand_asks_the_server_to_upgrade() {
    let mut game = game();
    let items = game.dim.simulation.state().base.items.clone();
    let mut inv = PlayerInv::new();
    let better = items.id("crusher_t2").unwrap();
    inv.inv.set(0, Some(ItemStack::new(better, 1)));
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let input = press(false);
    let out = aim(&mut game, &input, MACHINE, true);
    let mut ask = game.pick_remote_window(out.action);
    game.pick_remote_quick(&input, &out, Some(&s), &mut ask);
    let QuickReply::Done { cmds, .. } = game.remote_quick(MACHINE, Some(&window())) else {
        panic!("开了窗");
    };
    assert_eq!((cmds[0].kind, cmds[0].count), (Kind::Upgrade.code(), 1));
}
