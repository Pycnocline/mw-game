//! 联机机器窗口：服务端内容装进窗口，格子里的变化翻成工厂命令。

use super::*;
use crate::voxel_ui::{MachineCmd, KIND_TAKE};
use mw_play::{GeneratorWindow, MachineWindow, WindowState};

fn window(inputs: &[(&str, u32)], outputs: &[(&str, u32)]) -> MachineWindow {
    let own = |v: &[(&str, u32)]| v.iter().map(|(k, n)| (k.to_string(), *n)).collect();
    MachineWindow {
        rev: 4,
        state: WindowState::Idle,
        reason: 1,
        reason_item: String::new(),
        progress: (0, 0),
        energy: 0,
        inputs: own(inputs),
        outputs: own(outputs),
        generator: None,
        recipes: vec![],
        choice: None,
    }
}

fn opened(vui: &mut VoxelUi, g: &VoxelGame, win: &MachineWindow) -> BlockPos {
    let at = BlockPos::new(3, 70, 3);
    vui.adopt_remote_machine(g, at, &win.encode(), true)
        .unwrap();
    at
}

#[test]
fn server_contents_open_a_window_that_escape_closes() {
    let mut g = game();
    let mut vui = VoxelUi::new(&g).unwrap();
    let ctx = egui::Context::default();
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    let win = window(&[("iron_ingot", 3)], &[("gear", 2)]);
    let at = opened(&mut vui, &g, &win);
    assert!(vui.ui.machine_open());
    assert_eq!(vui.open_machine_pos(), Some(at));
    assert_eq!(vui.window(), crate::voxel_ui::window_ops::Window::Machine);
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    assert!(vui.ui.machine_open(), "窗口保持打开");
    assert!(vui.take_machine_cmds().is_empty(), "什么都没动就没有命令");
    vui.run(&mut g, &ctx, sized(escape()), &|_| {});
    assert!(!vui.ui.machine_open());
    vui.take_actions();
    assert_eq!(vui.open_machine_pos(), None);
}

#[test]
fn bad_bytes_open_nothing() {
    let g = game();
    let mut vui = VoxelUi::new(&g).unwrap();
    let at = BlockPos::new(3, 70, 3);
    assert!(vui.adopt_remote_machine(&g, at, &[9, 9], true).is_err());
    assert!(!vui.ui.machine_open());
}

#[test]
fn a_refresh_replaces_the_content_without_reopening() {
    let g = game();
    let mut vui = VoxelUi::new(&g).unwrap();
    let at = opened(&mut vui, &g, &window(&[("iron_ingot", 1)], &[]));
    let newer = window(&[("iron_ingot", 9)], &[("gear", 1)]);
    vui.adopt_remote_machine(&g, at, &newer.encode(), false)
        .unwrap();
    assert!(vui.ui.machine_open());
    assert_eq!(vui.open_machine_pos(), Some(at));
}

#[test]
fn a_free_generator_window_has_no_slots_to_command() {
    let mut g = game();
    let mut vui = VoxelUi::new(&g).unwrap();
    let mut win = window(&[], &[]);
    win.generator = Some(GeneratorWindow {
        output: (5, 10),
        free: true,
        fuel: (0, 0),
        fuel_items: vec![],
    });
    opened(&mut vui, &g, &win);
    vui.run(
        &mut g,
        &egui::Context::default(),
        sized(escape_free()),
        &|_| {},
    );
    assert!(vui.take_machine_cmds().is_empty());
}

#[test]
fn command_kinds_match_the_wire_codes() {
    let cmd = MachineCmd {
        pos: [1, 2, 3],
        kind: KIND_TAKE,
        item: "gear".into(),
        count: 2,
    };
    assert_eq!(cmd.kind, 2);
}
