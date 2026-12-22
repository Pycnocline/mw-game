//! 新建页的地形选择。
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, Title, TitleAction, UiEvent};

const SIZE: (f32, f32) = (640.0, 400.0);

fn at(list: &DrawList, label: &str) -> (f32, f32) {
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.0)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少 {label}"))
}

fn click(t: &mut Title, label: &str) -> Vec<TitleAction> {
    let mut list = DrawList::default();
    t.draw(&mut list);
    let (x, y) = at(&list, label);
    t.event(&UiEvent::Move { x, y });
    t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn create_page_picks_superflat_terrain_and_resets_it() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));
    assert!(click(&mut t, "地形：普通").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "地形：超平坦"));
    assert!(list.texts().any(|x| x.contains("没有树、矿、水")));
    let created = click(&mut t, "创建世界");
    assert!(matches!(
        created[..],
        [TitleAction::CreateWorld { flat: true, .. }]
    ));
    // 废城探险是固定地图，不带地形选择。
    click(&mut t, "稳定（单线程）");
    click(&mut t, "测试（区域并行）");
    assert!(matches!(
        click(&mut t, "创建世界")[..],
        [TitleAction::CreateWorld { flat: false, .. }]
    ));
    t.event(&UiEvent::Key(Key::Escape));
    t.event(&UiEvent::Key(Key::Enter));
    assert!(matches!(
        click(&mut t, "创建世界")[..],
        [TitleAction::CreateWorld { flat: false, .. }]
    ));
}
