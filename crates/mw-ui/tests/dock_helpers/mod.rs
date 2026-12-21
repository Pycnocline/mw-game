//! 查询栏测试用的点击与读画面。
use mw_items::{ItemId, PlayerInv};
use mw_ui::{Button, Data, DrawCmd, DrawList, Ui, UiAction, UiEvent};

pub fn tap(ui: &mut Ui, d: &Data, p: &mut PlayerInv, button: Button) -> Vec<UiAction> {
    ui.event(
        &UiEvent::Press {
            button,
            shift: false,
        },
        d,
        p,
        None,
    )
}

pub fn texts(ui: &Ui, d: &Data, p: &PlayerInv) -> Vec<String> {
    let mut list = DrawList::default();
    ui.draw_screen(d, p, None, &mut list);
    list.texts().map(str::to_owned).collect()
}

/// 指定物品第一个画在 `min_x` 右侧的图标中心。
pub fn icon_at(ui: &Ui, d: &Data, p: &PlayerInv, id: ItemId, min_x: f32) -> (f32, f32) {
    let mut list = DrawList::default();
    ui.draw_screen(d, p, None, &mut list);
    list.cmds
        .iter()
        .rev()
        .find_map(|c| match c {
            DrawCmd::Item { rect, item, .. } if *item == id && rect.x >= min_x => {
                Some((rect.x + rect.w / 2.0, rect.y + rect.h / 2.0))
            }
            _ => None,
        })
        .unwrap()
}
