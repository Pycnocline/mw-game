use super::*;
use panels::button;

const ROW_HEIGHT: f32 = 54.;

pub(super) fn draw(hud: &mut Hud, ui: &mut Ui, at: Pos2, s: &Status<'_>) -> Option<Action> {
    let clock = count(s.view, "now_ms") / 1000;
    let focus = s
        .target
        .filter(|b| b.machine())
        .map_or_else(String::new, |b| format!("{}   ·   ", b.label()));
    let time = format!("{focus}游戏时间  {} 分 {:02} 秒", clock / 60, clock % 60);
    text(ui.painter(), at + vec2(156., 36.), LEFT, time, 14., SOFT);
    let mut result = create(hud, ui, at);
    let v = s.view;
    let p = ui.painter();
    let metrics = [
        ("实存原料", "raw"),
        ("已预留", "reserved"),
        ("可用原料", "available"),
        ("在途", "in_transit"),
        ("成品", "stock"),
        ("已领取", "collected"),
    ];
    p.rect_filled(rect(at + vec2(0., 145.), 560., 64.), 8, TILE);
    for (i, (label, key)) in metrics.into_iter().enumerate() {
        let center = at + vec2(47. + 93. * i as f32, 165.);
        text(p, center, MID, label, 13., SOFT);
        text(
            p,
            center + vec2(0., 24.),
            MID,
            number(count(v, key)),
            16.,
            WHITE,
        );
    }
    let warehouse = count(v, "links") & 16 != 0;
    let room = count(v, "raw_capacity")
        .saturating_sub(count(v, "raw"))
        .min(10000);
    let supply = rect(at + vec2(0., 218.), 274., 34.);
    let label = format!("补充原料  +{}", number(room));
    if button(ui, supply, "supply", label, MINT, warehouse && room > 0) {
        result = Some(Action::Command("supply", room as u32));
    }
    let collect = supply.translate(vec2(286., 0.));
    if button(
        ui,
        collect,
        "collect",
        "领取全部成品",
        MINT,
        warehouse && count(v, "stock") > 0,
    ) {
        result = Some(Action::Command("collect", 0));
    }
    equipment(ui, at, s, &mut result);
    let jobs = tickets(v);
    let title = format!("订单记录   {}", jobs.len());
    text(p, at + vec2(0., 365.), LEFT, title, 16., WHITE);
    let more = if jobs.len() > 1 {
        "滚轮查看更多    ·    "
    } else {
        ""
    };
    let tip = format!(
        "{more}成品仓  {} / {}",
        number(count(v, "stock")),
        number(count(v, "capacity"))
    );
    text(p, at + vec2(560., 365.), RIGHT, tip, 13., SOFT);
    let area = rect(at + vec2(0., 383.), 560., 113.);
    if jobs.is_empty() {
        text(
            p,
            area.center(),
            MID,
            "暂无订单，输入件数即可排产",
            16.,
            SOFT,
        );
    } else {
        if jobs.len() == 1 {
            let tip = "取消订单后，已开工的批次会继续生产，成品转入公共库存。";
            text(p, area.left_bottom() - vec2(0., 22.), LEFT, tip, 14., SOFT);
        }
        let mut rows = ui.new_child(egui::UiBuilder::new().max_rect(area));
        egui::ScrollArea::vertical()
            .id_salt("jobs")
            .auto_shrink([false; 2])
            .show_rows(&mut rows, ROW_HEIGHT, jobs.len(), |ui, range| {
                for i in range {
                    if let Some(action) = ticket(ui, &jobs[jobs.len() - 1 - i], v) {
                        result = Some(action);
                    }
                }
            });
    }
    result
}

fn create(hud: &mut Hud, ui: &mut Ui, at: Pos2) -> Option<Action> {
    let p = ui.painter();
    icons::gear(p, at + vec2(9., 91.));
    text(p, at + vec2(27., 91.), LEFT, "精密齿轮", 17., WHITE);
    text(p, at + vec2(180., 91.), RIGHT, "数量", 15., SOFT);
    let field = rect(at + vec2(195., 74.), 170., 34.);
    p.rect_filled(field, 8, shade(255));
    let entry = egui::TextEdit::singleline(&mut hud.quantity)
        .font(FontId::proportional(17.))
        .text_color(WHITE)
        .frame(false)
        .margin(egui::Margin::symmetric(8, 6))
        .horizontal_align(egui::Align::Center)
        .char_limit(5);
    let editing = ui.put(field, entry);
    let outline = if editing.has_focus() || editing.hovered() {
        MINT
    } else {
        Color::from_rgb(67, 91, 103)
    };
    ui.painter()
        .rect_stroke(field, 8, (1., outline), egui::StrokeKind::Inside);
    let qty = hud.quantity.trim().parse::<u32>().unwrap_or_default();
    let valid = (100..=30_000).contains(&qty) && qty % 100 == 0;
    let color = if valid { SOFT } else { ALERT };
    let hint = "每单 100 至 30,000 件，数量须为 100 的倍数。交期按游戏时间计算。";
    text(ui.painter(), at + vec2(0., 126.), LEFT, hint, 14., color);
    let submit = rect(at + vec2(380., 72.), 180., 38.);
    button(ui, submit, "submit", "下达订单", GOLD, valid).then_some(Action::Command("order", qty))
}

fn equipment(ui: &Ui, at: Pos2, s: &Status<'_>, result: &mut Option<Action>) {
    let v = s.view;
    let press = count(v, "press_progress_ms") / 100;
    let assembly = count(v, "assembly_progress_ms") / 120;
    let queue = count(v, "waiting");
    let a = count(v, "pressing");
    let b = count(v, "assembling");
    let line = format!("冲压 {a} 件  {press}%     待装配 {queue} 件     装配 {b} 件  {assembly}%");
    text(ui.painter(), at + vec2(0., 277.), LEFT, line, 14., WHITE);
    let bits = count(v, "links");
    let (signal, color) = if bits & 16 == 0 {
        ("缺少仓库", ALERT)
    } else if !s.power {
        ("总电源关闭", ALERT)
    } else if bits & 3 != 3 {
        ("检查电缆", ALERT)
    } else if bits & 12 != 12 {
        ("检查运输管", ALERT)
    } else if count(v, "stock") >= count(v, "capacity") {
        ("成品仓已满", GOLD)
    } else {
        ("线路正常", MINT)
    };
    text(
        ui.painter(),
        at + vec2(560., 277.),
        RIGHT,
        signal,
        14.,
        color,
    );
    let power = if s.power {
        "关闭电源"
    } else {
        "接通电源"
    };
    let pause = if s.paused {
        "继续生产"
    } else {
        "暂停生产"
    };
    let speed = format!("生产倍率  {}×", s.speed);
    let actions = [
        (power, Action::TogglePower),
        (pause, Action::TogglePause),
        (&speed, Action::CycleSpeed),
    ];
    for (i, (label, cmd)) in actions.into_iter().enumerate() {
        let bounds = rect(at + vec2(i as f32 * 190., 300.), 180., 34.);
        if button(ui, bounds, cmd, label, WHITE, true) {
            *result = Some(cmd);
        }
    }
}

fn ticket(ui: &mut Ui, job: &Value, v: &Value) -> Option<Action> {
    let size = vec2(ui.available_width() - 10., ROW_HEIGHT);
    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    if !ui.is_rect_visible(r) {
        return None;
    }
    let p = ui.painter();
    let id = count(job, "id") as u32;
    let (label, color) = status(job);
    let qty = number(count(job, "delivered"));
    let units = number(count(job, "units"));
    let progress = format!("{qty} / {units} 件");
    p.rect_filled(r, 8, TILE);
    let at = r.min + vec2(12., 16.);
    text(p, at, LEFT, format!("#{id}    精密齿轮"), 15., WHITE);
    text(p, at + vec2(133., 0.), LEFT, label, 14., color);
    text(p, at + vec2(0., 22.), LEFT, progress, 13., SOFT);
    text(p, at + vec2(415., 22.), RIGHT, eta(job, v), 13., WHITE);
    meter(p, rect(at + vec2(218., -3.), 197., 6.), job, GOLD);
    let cancel = rect(r.right_center() - vec2(104., 17.), 92., 34.);
    if active(job) && button(ui, cancel, ("cancel", id), "取消订单", ALERT, true) {
        return Some(Action::Command("cancel", id));
    }
    None
}
