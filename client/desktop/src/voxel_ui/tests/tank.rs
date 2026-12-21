//! 储罐页：单机读本机连柱开页，联机收到服务端内容开页，两边画出同样的文字。

use super::*;
use mw_play::{TankCell, TankWindow};

/// 竖着叠两个储罐，下面那个装了水。
fn two_tanks(g: &mut VoxelGame) -> BlockPos {
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    let tank = g.registry().lookup("base:tank").unwrap();
    g.set_block(at, tank);
    g.set_block(at.offset([0, 1, 0]), tank);
    g.frame(&FrameInput::default(), 0.016);
    let t = g.tank_at(at).expect("a tank");
    t.write().unwrap().fill(1, 5_000).unwrap();
    at
}

fn texts(vui: &VoxelUi, g: &VoxelGame) -> Vec<String> {
    let mut list = mw_ui::DrawList::default();
    let data = mw_ui::Data {
        items: g.items(),
        recipes: g.recipes(),
    };
    vui.ui.ui.draw(&data, vui.ui.player(), None, &mut list);
    list.cmds
        .iter()
        .filter_map(|c| match c {
            mw_ui::DrawCmd::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_right_click_on_a_tank_is_reported_and_opens_the_page_with_the_column() {
    let mut g = game();
    let at = two_tanks(&mut g);
    assert!(g.is_tank_at(at));
    assert!(!g.is_tank_at(at.offset([0, 5, 0])));
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_tank(&g, at);
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Tank(_)));
    assert!(vui.take_actions().contains(&UiAction::Opened));
    let t = texts(&vui, &g);
    let total = mw_ui::i18n::tr_args("ui.tank.total", &[("amount", "5000"), ("cap", "24000")]);
    let empty = mw_ui::i18n::tr_args("ui.tank.row_empty", &[("cap", "12000")]);
    assert!(t.contains(&total), "{t:?}");
    assert!(t.contains(&empty), "上面那个罐是空的：{t:?}");
    assert!(
        t.iter().any(|s| s.contains("5000 / 12000")),
        "下面那个罐装了 5000 毫升：{t:?}"
    );
    // 不是储罐的地方什么也不开。
    let mut other = VoxelUi::new(&g).unwrap();
    other.open_tank(&g, at.offset([0, 5, 0]));
    assert!(matches!(other.ui.ui.screen, mw_ui::Screen::Hud));
}

#[test]
fn online_the_server_content_opens_the_same_page_and_refresh_is_ignored() {
    let g = game();
    let at = BlockPos::new(3, 9, 3);
    let win = TankWindow {
        rev: 2,
        at: 0,
        cells: vec![
            TankCell {
                fluid: Some("water".into()),
                amount: 7_000,
                capacity: 12_000,
            },
            TankCell {
                fluid: None,
                amount: 0,
                capacity: 12_000,
            },
        ],
    };
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    // 窗口外的刷新（open 为假）不开页。
    vui.adopt_remote_machine(&g, at, &win.encode(), false)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Hud));
    vui.adopt_remote_machine(&g, at, &win.encode(), true)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, mw_ui::Screen::Tank(_)));
    let t = texts(&vui, &g);
    let total = mw_ui::i18n::tr_args("ui.tank.total", &[("amount", "7000"), ("cap", "24000")]);
    assert!(t.contains(&total), "{t:?}");
    // 损坏的字节回错误说明，不开页。
    let mut bad = win.encode();
    bad.pop();
    let mut other = VoxelUi::new(&g).unwrap();
    assert!(other.adopt_remote_machine(&g, at, &bad, true).is_err());
}
