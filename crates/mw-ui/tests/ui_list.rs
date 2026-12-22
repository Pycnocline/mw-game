use mw_items::PlayerInv;
use mw_ui::{
    Button, Data, DrawCmd, DrawList, ListChoice, ListRow, Screen, Settings, Ui, UiAction, UiEvent,
};
mod common;
use common::*;

const PRESS: UiEvent = UiEvent::Press {
    button: Button::Left,
    shift: false,
};

struct Fixture {
    ui: Ui,
    p: PlayerInv,
    w: World,
    ids: Vec<mw_items::ItemId>,
}

fn start(cap: usize) -> Fixture {
    let w = world();
    let ids: Vec<_> = ["stone", "dirt", "sand"]
        .iter()
        .map(|k| w.items.id(k).unwrap())
        .collect();
    let mut ui = Ui::new(SIZE, Settings::default());
    let row = |label: &str, items: Vec<_>| ListRow {
        label: label.into(),
        items,
        rule: None,
    };
    ui.open_list(
        "分拣管".into(),
        vec![row("出口 1", vec![ids[0]]), row("出口 2", vec![])],
        ids.iter()
            .map(|&id| (id, w.items.get(id).key.clone()))
            .collect(),
        cap,
    );
    Fixture {
        ui,
        p: PlayerInv::new(),
        w,
        ids,
    }
}

impl Fixture {
    fn send(&mut self, ev: UiEvent) -> Vec<UiAction> {
        let d = Data {
            items: &self.w.items,
            recipes: &self.w.recipes,
        };
        self.ui.event(&ev, &d, &mut self.p, None)
    }

    /// 画一帧，返回每个物品图标的中心点，按画的先后。
    fn icons(&self) -> Vec<(mw_items::ItemId, f32, f32)> {
        let d = Data {
            items: &self.w.items,
            recipes: &self.w.recipes,
        };
        let mut list = DrawList::default();
        self.ui.draw(&d, &self.p, None, &mut list);
        list.cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Item { rect, item, .. } => {
                    Some((*item, rect.x + rect.w / 2.0, rect.y + rect.h / 2.0))
                }
                _ => None,
            })
            .collect()
    }

    fn click(&mut self, x: f32, y: f32) -> Vec<UiAction> {
        self.send(UiEvent::Move { x, y });
        self.send(PRESS)
    }

    fn apply(&mut self) -> Vec<Vec<mw_items::ItemId>> {
        match self.send(UiEvent::Key(mw_ui::Key::Enter)).remove(0) {
            UiAction::ApplyLists(ListChoice { rows, .. }) => rows,
            other => panic!("不是应用：{other:?}"),
        }
    }
}

#[test]
fn candidates_go_into_the_selected_row_and_listed_items_are_removed_by_click() {
    let mut f = start(2);
    assert!(matches!(f.ui.screen, Screen::List(_)));
    // 图标顺序：出口 1 的一项，再是三个候选。
    let icons = f.icons();
    assert_eq!(icons.len(), 4);
    // 选中出口 2：点它的名字。
    let mut list = DrawList::default();
    let d = Data {
        items: &f.w.items,
        recipes: &f.w.recipes,
    };
    f.ui.draw(&d, &f.p, None, &mut list);
    let (lx, ly) = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == "出口 2" => Some((*x + 4.0, *y + 6.0)),
            _ => None,
        })
        .unwrap();
    f.click(lx, ly);
    // 点候选里的第二项（dirt）和第三项（sand）。
    let (_, x, y) = icons[2];
    f.click(x, y);
    let (_, x, y) = icons[3];
    f.click(x, y);
    // 名单里的物品点一下就取消：出口 1 的 stone 在最前面。
    let (_, x, y) = f.icons()[0];
    f.click(x, y);
    assert_eq!(f.apply(), vec![vec![], vec![f.ids[1], f.ids[2]]]);
}

#[test]
fn a_row_never_exceeds_its_cap_or_repeats_an_item() {
    let mut f = start(1);
    let icons = f.icons();
    let (_, x, y) = icons[1]; // 出口 1 已有 stone，候选 stone：重复不加
    f.click(x, y);
    let (_, x, y) = icons[2]; // 上限 1，已满，dirt 加不进去
    f.click(x, y);
    assert_eq!(f.apply(), vec![vec![f.ids[0]], vec![]]);
}

#[test]
fn escape_cancels_without_applying() {
    let mut f = start(2);
    assert_eq!(
        f.send(UiEvent::Key(mw_ui::Key::Escape)),
        vec![UiAction::Closed]
    );
}

impl Fixture {
    fn draw(&self) -> DrawList {
        let d = Data {
            items: &self.w.items,
            recipes: &self.w.recipes,
        };
        let mut list = DrawList::default();
        self.ui.draw(&d, &self.p, None, &mut list);
        list
    }

    /// 点第一个带这段文字的位置。
    fn click_text(&mut self, wanted: &str) -> Vec<UiAction> {
        let at = self.draw().cmds.iter().find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == wanted => Some((*x, *y + 6.0)),
            _ => None,
        });
        let (x, y) = at.unwrap_or_else(|| panic!("界面上没有“{wanted}”"));
        self.click(x, y)
    }

    fn rules(&mut self) -> Vec<Option<String>> {
        match self.send(UiEvent::Key(mw_ui::Key::Enter)).remove(0) {
            UiAction::ApplyLists(ListChoice { rules, .. }) => rules,
            other => panic!("不是应用：{other:?}"),
        }
    }
}

#[test]
fn a_rule_is_built_from_cards_and_returned_as_text() {
    let mut f = start(2);
    f.click_text("规则");
    f.click_text("白名单");
    f.click_text("加一条条件");
    f.click_text("输入文字");
    for c in "石".chars() {
        f.send(UiEvent::Char(c));
    }
    // 回车先回到名单页，再回车才应用。
    f.send(UiEvent::Key(mw_ui::Key::Enter));
    assert_eq!(f.rules(), vec![Some("black;all;name=石".into()), None]);
}

#[test]
fn picking_a_candidate_records_its_key_and_leaving_discards_the_edit() {
    let mut f = start(2);
    f.click_text("规则");
    f.click_text("加一条条件");
    f.click_text("名称包含");
    f.click_text("点下面的物品");
    let (_, x, y) = *f.icons().last().unwrap();
    f.click(x, y);
    f.click_text("确定");
    assert_eq!(f.rules(), vec![Some("white;all;item=sand".into()), None]);

    let mut f = start(2);
    f.click_text("规则");
    f.click_text("加一条条件");
    f.send(UiEvent::Key(mw_ui::Key::Escape));
    assert_eq!(f.rules(), vec![None, None]);
}
