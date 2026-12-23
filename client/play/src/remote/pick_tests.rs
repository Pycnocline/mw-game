//! 联机中键选取：选格、生存背包交换、创造取物都排出对应远程命令，并在服务端应用后保持一致。

use super::tests::remote;
use super::RemoteCmd;
use crate::survival::{Mode, Survival};
use glam::IVec3;
use mw_items::transfer::click_left;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_player::{FrameInput, Hit};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

fn apply_server_cmd(server: &mut PlayerInv, creative: bool, items: &ItemRegistry, cmd: &RemoteCmd) {
    match *cmd {
        RemoteCmd::Inv { kind: 3, slot, .. } => server.select(usize::from(slot)),
        RemoteCmd::Inv {
            kind: 0,
            slot,
            button: 0,
            ..
        } => {
            click_left(
                items,
                server.inv.slot_mut(usize::from(slot)),
                &mut server.cursor,
            );
        }
        RemoteCmd::Palette { item, button: 4 } => {
            assert!(creative);
            let id = mw_items::ItemId(item);
            server.cursor.0 = Some(ItemStack::new(id, items.max_stack(id)));
        }
        RemoteCmd::Palette { button: 3, .. } => {
            assert!(creative);
            server.cursor.0 = None;
        }
        ref other => panic!("unexpected remote pick command: {other:?}"),
    }
}

fn setup_stone() -> (
    crate::VoxelGame,
    std::sync::Arc<ItemRegistry>,
    Hit,
    [f32; 3],
    [f32; 3],
) {
    let mut game = remote();
    let stone = game.registry.lookup("base:stone").unwrap();
    let at = BlockPos::new(4, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(at.local(), stone);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    let items = game.dim.simulation.state().base.items.clone();
    let hit = Hit {
        cell: IVec3::new(4, 3, 3),
        normal: IVec3::Y,
        distance: 2.0,
    };
    let eye = [4.5, 5.0, 3.5];
    let dir = [0.0, -1.0, 0.0];
    (game, items, hit, eye, dir)
}

#[test]
fn remote_pick_hotbar_switch_syncs_selection_and_persists_next_frame() {
    let (mut game, items, hit, eye, dir) = setup_stone();
    let stone = items.id("stone").unwrap();
    game.adopt_server_selection(0);
    let mut client = PlayerInv::new();
    client.sync(&items);
    client.inv.set(4, Some(ItemStack::new(stone, 12)));
    client.select(0);
    let mut server = client.clone();

    let mut s = Survival {
        inv: &mut client,
        items: &items,
        mode: Mode::Survival,
    };
    assert_eq!(game.pick_look(&mut s, Some(hit), eye, dir), None);
    assert_eq!(s.inv.selected, 4);
    assert_eq!(game.player().hotbar.selected(), 4);
    let mut cmds: Vec<RemoteCmd> = game.remote_select_cmd().into_iter().collect();
    cmds.extend(game.remote_use_cmds());
    assert_eq!(
        cmds,
        [RemoteCmd::Inv {
            kind: 3,
            slot: 4,
            slot2: 0,
            button: 0,
        }]
    );
    for cmd in &cmds {
        apply_server_cmd(&mut server, false, &items, cmd);
    }
    game.adopt_server_selection(server.selected);
    game.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert_eq!(s.inv.selected, 4);
    assert_eq!(server.selected, 4);
    assert_eq!(s.inv.inv.get(4), server.inv.get(4));
}

#[test]
fn remote_pick_survival_swap_converges_with_server() {
    let (mut game, items, hit, eye, dir) = setup_stone();
    let (stone, dirt) = (items.id("stone").unwrap(), items.id("dirt").unwrap());
    game.adopt_server_selection(1);
    let mut client = PlayerInv::new();
    client.sync(&items);
    client.inv.set(1, Some(ItemStack::new(dirt, 3)));
    client.inv.set(12, Some(ItemStack::new(stone, 7)));
    client.select(1);
    let mut server = client.clone();

    let mut s = Survival {
        inv: &mut client,
        items: &items,
        mode: Mode::Survival,
    };
    assert_eq!(game.pick_look(&mut s, Some(hit), eye, dir), None);
    let mut cmds: Vec<RemoteCmd> = game.remote_select_cmd().into_iter().collect();
    cmds.extend(game.remote_use_cmds());
    assert_eq!(
        cmds,
        [
            RemoteCmd::Inv {
                kind: 0,
                slot: 12,
                slot2: 0,
                button: 0,
            },
            RemoteCmd::Inv {
                kind: 0,
                slot: 1,
                slot2: 0,
                button: 0,
            },
            RemoteCmd::Inv {
                kind: 0,
                slot: 12,
                slot2: 0,
                button: 0,
            },
        ]
    );
    for cmd in &cmds {
        apply_server_cmd(&mut server, false, &items, cmd);
    }
    assert_eq!(server.inv.get(1).unwrap().item, stone);
    assert_eq!(server.inv.get(12).unwrap().item, dirt);
    assert_eq!(server.cursor.0, None);
    assert_eq!(server.selected, 1);
}

#[test]
fn remote_pick_survival_skips_swap_when_cursor_is_occupied() {
    let (mut game, items, hit, eye, dir) = setup_stone();
    let (stone, dirt) = (items.id("stone").unwrap(), items.id("dirt").unwrap());
    game.adopt_server_selection(0);
    let mut client = PlayerInv::new();
    client.sync(&items);
    client.inv.set(12, Some(ItemStack::new(stone, 7)));
    client.cursor.0 = Some(ItemStack::new(dirt, 2));
    let mut s = Survival {
        inv: &mut client,
        items: &items,
        mode: Mode::Survival,
    };
    assert_eq!(game.pick_look(&mut s, Some(hit), eye, dir), None);
    assert!(game.remote_use_cmds().is_empty());
    assert_eq!(s.inv.cursor.0.unwrap().item, dirt);
    assert_eq!(s.inv.inv.get(12).unwrap().item, stone);
}

#[test]
fn remote_pick_creative_palette_fills_empty_or_replaces_full_hotbar_and_converges() {
    let (mut game, items, hit, eye, dir) = setup_stone();
    let (stone, dirt) = (items.id("stone").unwrap(), items.id("dirt").unwrap());
    game.adopt_server_selection(0);
    let mut client = PlayerInv::new();
    client.sync(&items);
    client.inv.set(0, Some(ItemStack::new(dirt, 1)));
    client.select(0);
    let mut server = client.clone();

    let mut s = Survival {
        inv: &mut client,
        items: &items,
        mode: Mode::Creative,
    };
    assert_eq!(game.pick_look(&mut s, Some(hit), eye, dir), None);
    let mut cmds: Vec<RemoteCmd> = game.remote_select_cmd().into_iter().collect();
    cmds.extend(game.remote_use_cmds());
    assert_eq!(
        cmds,
        [
            RemoteCmd::Inv {
                kind: 3,
                slot: 1,
                slot2: 0,
                button: 0,
            },
            RemoteCmd::Palette {
                item: stone.0,
                button: 4,
            },
            RemoteCmd::Inv {
                kind: 0,
                slot: 1,
                slot2: 0,
                button: 0,
            },
            RemoteCmd::Palette { item: 0, button: 3 },
        ]
    );
    for cmd in &cmds {
        apply_server_cmd(&mut server, true, &items, cmd);
    }
    assert_eq!(server.selected, 1);
    assert_eq!(server.inv.get(1).unwrap().item, stone);
    assert_eq!(server.inv.get(1).unwrap().count, items.max_stack(stone));
    assert_eq!(server.cursor.0, None);
    game.adopt_server_selection(server.selected);
    game.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert_eq!(s.inv.selected, 1);

    // 快捷栏全满时替换当前格：垃圾格清掉被换下的旧物品。
    for i in 0..9 {
        s.inv.inv.set(i, Some(ItemStack::new(dirt, 1)));
    }
    s.inv.select(3);
    let mut server_full = s.inv.clone();
    game.adopt_server_selection(3);
    assert_eq!(game.pick_look(&mut s, Some(hit), eye, dir), None);
    let mut cmds: Vec<RemoteCmd> = game.remote_select_cmd().into_iter().collect();
    cmds.extend(game.remote_use_cmds());
    for cmd in &cmds {
        apply_server_cmd(&mut server_full, true, &items, cmd);
    }
    assert_eq!(server_full.selected, 3);
    assert_eq!(server_full.inv.get(3).unwrap().item, stone);
    assert_eq!(server_full.cursor.0, None);
}
