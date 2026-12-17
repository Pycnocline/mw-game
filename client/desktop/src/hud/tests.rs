use super::*;
use egui::{Event, PointerButton, RawInput, Shape};
use serde_json::json;

#[test]
fn display_time_and_units() {
    assert_eq!(number(0), "0");
    assert_eq!(number(1_001_094), "1,001,094");
    let job = json!({"status":"running", "eta_ms":1225000});
    assert_eq!(eta(&job, &json!({"now_ms":385000})), "剩余 14 分 00 秒");
    let job = json!({"status":"blocked", "blocked_reason":"pipe_broken"});
    assert_eq!(eta(&job, &Value::Null), "运输管断开");
    let job = json!({"status":"blocked", "blocked_reason":"raw_shortage", "shortage":20_000});
    assert_eq!(eta(&job, &Value::Null), "缺少 20,000 件原料");
    let job = json!({"status":"blocked", "blocked_reason":"warehouse_full"});
    let view = json!({"capacity":10000,"stock":5000,"batch_units":100});
    assert_eq!(eta(&job, &view), "交付前需取货");
    let view = json!({"capacity":10000,"stock":10000,"batch_units":100});
    assert_eq!(eta(&job, &view), "成品仓已满");
}

#[derive(Default)]
struct Screen {
    hud: Hud,
    ctx: Context,
}

impl Screen {
    fn click(&mut self, panel: Panel, label: &str) -> Option<Action> {
        let view = json!({
            "links":31, "raw_capacity":30000, "raw":25900, "stock":3000,
            "orders":[{"id":1,"status":"running","units":10000,"delivered":3000}]
        });
        let state = Status {
            panel,
            view: &view,
            power: true,
            paused: false,
            speed: 5,
            selected: 5,
            flying: false,
            target: None,
            toast: "",
            locked: false,
        };
        let mut action = None;
        let mut frame = |events| {
            let input = RawInput {
                screen_rect: Some(rect(Pos2::ZERO, 960., 600.)),
                events,
                ..Default::default()
            };
            self.ctx
                .run(input, |ctx| action = self.hud.draw(ctx, &state))
        };
        let out = frame(vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing label {label}"));
        for pressed in [true, false] {
            frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }
        action
    }
}

#[test]
fn replacing_progress_requires_confirmation() {
    let mut screen = Screen::default();
    for (label, action) in [
        ("新建空白工场", Action::New(false)),
        ("重开示范产线", Action::New(true)),
        ("读取存档", Action::Load),
        ("退出游戏", Action::Quit),
    ] {
        assert_eq!(screen.click(Panel::Menu, label), None);
        assert_eq!(screen.click(Panel::Menu, "取消"), None);
        assert_eq!(screen.click(Panel::Menu, label), None);
        assert_eq!(screen.click(Panel::Menu, label), Some(action));
    }
}

#[test]
fn order_commands_carry_the_visible_values() {
    let mut screen = Screen::default();
    assert_eq!(
        screen.click(Panel::Menu, "生产订单"),
        Some(Action::Open(Panel::Orders))
    );
    for (label, command, value) in [
        ("下达订单", "order", 10000),
        ("取消订单", "cancel", 1),
        ("补充原料  +4,100", "supply", 4100),
        ("领取全部成品", "collect", 0),
    ] {
        assert_eq!(
            screen.click(Panel::Orders, label),
            Some(Action::Command(command, value))
        );
    }
    screen.hud.quantity = "111".to_string();
    assert_eq!(screen.click(Panel::Orders, "下达订单"), None);
    assert_eq!(screen.click(Panel::Play, "订单"), None);
}
