use super::*;

pub(super) fn button(
    ui: &Ui,
    area: Rect,
    key: impl std::hash::Hash,
    label: impl ToString,
    tint: Color,
    enabled: bool,
) -> bool {
    let p = ui.painter();
    let (bg, fg) = if tint == GOLD {
        (GOLD, INK)
    } else {
        (TILE, tint)
    };
    if !enabled {
        p.rect_filled(area, 8, TILE.gamma_multiply(0.5));
        text(p, area.center(), MID, label, 15., SOFT.gamma_multiply(0.6));
        return false;
    }
    let response = ui
        .interact(area, ui.id().with(key), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if response.is_pointer_button_down_on() {
        bg.lerp_to_gamma(INK, 0.25)
    } else if response.hovered() {
        bg.lerp_to_gamma(WHITE, 0.14)
    } else {
        bg
    };
    p.rect_filled(area, 8, fill);
    text(p, area.center(), MID, label, 15., fg);
    response.clicked()
}

pub(super) fn draw(hud: &mut Hud, ui: &mut Ui, s: &Status<'_>) -> Option<Action> {
    let (size, title) = match s.panel {
        Panel::Menu if hud.confirmation.is_some() => (vec2(432., 200.), "确认操作"),
        Panel::Menu => (vec2(450., 424.), "工场菜单"),
        Panel::Help => (vec2(584., 486.), "操作指南"),
        Panel::Orders => (vec2(608., 516.), "生产订单"),
        Panel::Play => return None,
    };
    let area = Rect::from_center_size(ui.max_rect().center(), size);
    let origin = area.min + vec2(24., 0.);
    let p = ui.painter();
    card(p, area, 18, INK);
    icons::logo(p, origin + vec2(14., 36.));
    text(p, origin + vec2(40., 36.), LEFT, title, 22., WHITE);
    if !s.toast.is_empty() {
        play::chip(p, area.center_top() - vec2(0., 22.), s.toast, 15., MINT);
    }
    if let Some(action) = hud.confirmation.take() {
        return confirm(hud, ui, origin, action);
    }
    let close = rect(area.right_top() + vec2(-132., 19.), 108., 34.);
    if button(ui, close, "return", "返回游戏", MINT, true) {
        return Some(Action::Open(Panel::Play));
    }
    match s.panel {
        Panel::Menu => menu(hud, ui, origin),
        Panel::Orders => orders::draw(hud, ui, origin, s),
        Panel::Help => help(ui, origin),
        Panel::Play => None,
    }
}

fn menu(hud: &mut Hud, ui: &Ui, at: Pos2) -> Option<Action> {
    text(
        ui.painter(),
        at + vec2(0., 81.),
        LEFT,
        "海岬工场    /    单人世界已暂停",
        15.,
        SOFT,
    );
    let items = [
        ("生产订单", Action::Open(Panel::Orders), GOLD),
        ("操作指南", Action::Open(Panel::Help), WHITE),
        ("保存进度", Action::Save, WHITE),
        ("读取存档", Action::Load, WHITE),
        ("重开示范产线", Action::New(true), WHITE),
        ("新建空白工场", Action::New(false), WHITE),
        ("返回起点", Action::Home, WHITE),
        ("退出游戏", Action::Quit, ALERT),
    ];
    for (i, (label, cmd, tint)) in items.into_iter().enumerate() {
        let pos = at + vec2((i % 2) as f32 * 207., 112. + (i / 2) as f32 * 61.);
        if button(ui, rect(pos, 195., 48.), cmd, label, tint, true) {
            if matches!(cmd, Action::Load | Action::New(_) | Action::Quit) {
                hud.confirmation = Some(cmd);
            } else {
                return Some(cmd);
            }
        }
    }
    text(
        ui.painter(),
        at + vec2(0., 383.),
        LEFT,
        "示范产线从第 385 秒开始。空白工场需要自行搭建。",
        14.,
        SOFT,
    );
    None
}

fn confirm(hud: &mut Hud, ui: &Ui, at: Pos2, action: Action) -> Option<Action> {
    let label = match action {
        Action::New(true) => "重开示范产线",
        Action::New(false) => "新建空白工场",
        Action::Load => "读取存档",
        _ => "退出游戏",
    };
    let question = format!("确定要{label}吗？");
    let desc = if matches!(action, Action::New(_)) {
        "当前工场将被替换，请确认已保留所需进度。"
    } else {
        "请确认已保存需要保留的进度。"
    };
    text(ui.painter(), at + vec2(0., 80.), LEFT, question, 17., WHITE);
    text(ui.painter(), at + vec2(0., 108.), LEFT, desc, 14., SOFT);
    if button(
        ui,
        rect(at + vec2(0., 139.), 186., 39.),
        "back",
        "取消",
        WHITE,
        true,
    ) {
        return None;
    }
    if button(
        ui,
        rect(at + vec2(198., 139.), 186., 39.),
        "accept",
        label,
        GOLD,
        true,
    ) {
        return Some(action);
    }
    hud.confirmation = Some(action);
    None
}

fn help(ui: &Ui, at: Pos2) -> Option<Action> {
    let p = ui.painter();
    let rows = [
        (
            "W A S D    /    鼠标",
            "移动和环顾。空格跳跃，Ctrl 冲刺，Shift 潜行",
        ),
        ("F    /    空格    /    Shift", "切换飞行，飞行时上升或下降"),
        ("1 – 8    /    滚轮", "切换快捷栏物品"),
        ("左键    /    右键", "拆除方块，或在选中表面放置方块"),
        ("Z    /    R", "撤销建造操作，或返回起点"),
        ("E    /    O    /    G", "检查设备，打开订单台，切换总电源"),
        ("P    /    T    /    K", "暂停生产，调整生产倍率，保存进度"),
        ("H    /    Esc", "查看帮助。Esc 打开菜单或关闭面板"),
    ];
    for (i, (keys, info)) in rows.iter().enumerate() {
        let pos = at + vec2(0., 85. + i as f32 * 31.);
        text(p, pos, LEFT, keys, 15., GOLD);
        text(p, pos + vec2(168., 0.), LEFT, info, 15., WHITE);
    }
    p.rect_filled(rect(at + vec2(0., 332.), 536., 78.), 10, TILE);
    let guide = concat!(
        "用电缆把发电机接到冲压机和装配机。用运输管依次连接冲压机、\n",
        "装配机和仓库。每种设备可放一台。每段至少铺一格管或线。"
    );
    text(p, at + vec2(16., 371.), LEFT, guide, 15., SOFT);
    let start = rect(at + vec2(0., 424.), 536., 39.);
    button(ui, start, "orders", "打开订单台", GOLD, true).then_some(Action::Open(Panel::Orders))
}
