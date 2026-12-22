use mw_items::PlayerInv;
use mw_ui::{Button, Data, DrawCmd, DrawList, Settings, TankRow, Ui, UiAction, UiEvent};
mod common;
use common::*;

fn rows() -> Vec<TankRow> {
    vec![
        TankRow {
            label: "水 · 5000 / 12000 毫升".into(),
            fill: 5.0 / 12.0,
            marked: true,
            color: mw_ui::draw::Color::rgb(0x2f6fd0),
        },
        TankRow {
            label: "空 · 容量 12000 毫升".into(),
            fill: 0.0,
            marked: false,
            color: mw_ui::draw::Color::rgb(0),
        },
    ]
}

fn open() -> (Ui, PlayerInv, World) {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_tank("储罐".into(), rows(), "连柱合计 5000 / 24000 毫升".into());
    (ui, PlayerInv::new(), world())
}

fn send(ui: &mut Ui, p: &mut PlayerInv, w: &World, ev: UiEvent) -> Vec<UiAction> {
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    ui.event(&ev, &d, p, None)
}

fn texts(ui: &Ui, p: &PlayerInv, w: &World) -> Vec<String> {
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut list = DrawList::default();
    ui.draw(&d, p, None, &mut list);
    list.cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_page_shows_each_cell_and_the_column_total() {
    let (ui, p, w) = open();
    let t = texts(&ui, &p, &w);
    for want in [
        "水 · 5000 / 12000 毫升",
        "空 · 容量 12000 毫升",
        "连柱合计 5000 / 24000 毫升",
    ] {
        assert!(t.iter().any(|s| s == want), "缺 {want}: {t:?}");
    }
}

#[test]
fn escape_enter_and_the_close_button_only_close_the_page() {
    for ev in [
        UiEvent::Key(mw_ui::Key::Escape),
        UiEvent::Key(mw_ui::Key::Enter),
    ] {
        let (mut ui, mut p, w) = open();
        assert_eq!(send(&mut ui, &mut p, &w, ev), vec![UiAction::Closed]);
    }
    // 点关闭按钮：先把指针移上去再按下。
    let (mut ui, mut p, w) = open();
    let (bx, by) = {
        let d = Data {
            items: &w.items,
            recipes: &w.recipes,
        };
        let mut list = DrawList::default();
        ui.draw(&d, &p, None, &mut list);
        let (x, y, _) = list
            .cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == "关闭" => Some((*x, *y, ())),
                _ => None,
            })
            .next()
            .expect("close label");
        (x, y)
    };
    send(&mut ui, &mut p, &w, UiEvent::Move { x: bx, y: by + 6.0 });
    let acts = send(
        &mut ui,
        &mut p,
        &w,
        UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
    );
    assert_eq!(acts, vec![UiAction::Closed]);
}

#[test]
fn clicking_elsewhere_does_nothing() {
    let (mut ui, mut p, w) = open();
    send(&mut ui, &mut p, &w, UiEvent::Move { x: 1.0, y: 1.0 });
    let acts = send(
        &mut ui,
        &mut p,
        &w,
        UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
    );
    assert!(acts.is_empty());
}
