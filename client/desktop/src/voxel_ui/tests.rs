//! 体素界面的窗口测试。

#[cfg(feature = "factory")]
mod covers;
#[cfg(feature = "factory")]
mod frequency;
#[cfg(feature = "factory")]
mod open;
mod pause;
#[cfg(feature = "factory")]
mod sorter;
#[cfg(feature = "factory")]
mod tank;
use super::*;
use mw_stream::StreamConfig;
#[cfg(feature = "factory")]
use mw_ui::TagChoice;

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g
}

fn escape_free() -> egui::RawInput {
    egui::RawInput::default()
}

fn sized(mut raw: egui::RawInput) -> egui::RawInput {
    raw.screen_rect = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(1280., 800.),
    ));
    raw
}

#[cfg(feature = "factory")]
fn escape() -> egui::RawInput {
    egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    }
}

#[cfg(feature = "factory")]
#[test]
fn a_machine_opens_in_a_window_and_esc_closes_it() {
    let mut g = game();
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    let press = g.registry().lookup("base:press").unwrap();
    g.set_block(at, press);
    g.frame(&FrameInput::default(), 0.016);
    assert!(
        g.industry().is_some_and(|i| i.is_machine(at)),
        "放下的压机成了机器"
    );
    let mut vui = VoxelUi::new(&g).unwrap();
    let ctx = egui::Context::default();
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    vui.open_machine(&mut g, at);
    assert!(vui.ui.machine_open());
    assert!(vui.take_actions().contains(&UiAction::Opened));
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    assert!(vui.ui.machine_open(), "窗口保持打开");
    vui.run(&mut g, &ctx, sized(escape()), &|_| {});
    assert!(!vui.ui.machine_open());
    assert!(vui.take_actions().contains(&UiAction::Closed));
}

#[cfg(feature = "factory")]
#[test]
fn breaking_the_machine_under_an_open_window_closes_it() {
    let mut g = game();
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    g.set_block(at, g.registry().lookup("base:press").unwrap());
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_machine(&mut g, at);
    g.set_block(at, mw_world::AIR);
    g.frame(&FrameInput::default(), 0.016);
    vui.run(
        &mut g,
        &egui::Context::default(),
        Default::default(),
        &|_| {},
    );
    assert!(!vui.ui.machine_open());
}

#[cfg(feature = "factory")]
#[test]
fn the_label_picker_tags_the_whole_conduit_network() {
    let mut g = game();
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    let id = g.registry().lookup("base:pipe_t0").unwrap();
    g.set_block(at, id);
    g.set_block(BlockPos::new(at.x + 1, at.y, at.z), id);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_label(&g, at, 5);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Label(_)));
    let pick = TagChoice {
        tag: 5,
        name: "铁线".into(),
        icon: Some(2),
        color: None,
    };
    let note = vui.apply_tag(&mut g, pick);
    assert!(note.contains("已给 2 段"), "{note}");
    assert_eq!(g.pick_tag(at), Some(5));
    assert_eq!(g.conduits().unwrap().looks().name(5), "铁线");
    assert_eq!(
        vui.apply_tag(&mut g, TagChoice::default()),
        "",
        "没有目标就不动"
    );
}

#[test]
fn a_chest_opens_in_a_window_and_closes_when_broken() {
    let mut g = game();
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    g.set_block(at, g.registry().lookup("base:chest").unwrap());
    let mut vui = VoxelUi::new(&g).unwrap();
    let ctx = egui::Context::default();
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    vui.open_chest(&mut g, at);
    assert!(vui.ui.machine_open());
    assert!(vui.take_actions().contains(&UiAction::Opened));
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    assert!(vui.ui.machine_open(), "窗口保持打开");
    g.set_block(at, mw_world::AIR);
    g.frame(&FrameInput::default(), 0.016);
    vui.run(&mut g, &ctx, sized(escape_free()), &|_| {});
    assert!(!vui.ui.machine_open(), "箱子被拆，窗口关掉");
}
