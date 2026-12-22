use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput};
use mw_items::PlayerInv;
use mw_sandbox::builtin;
use mw_ui::{Button, Data, DrawList, Settings, Ui, UiEvent};
use mw_uipaint::{paint, FlatIcons, Translator};

fn press(pos: Pos2, pressed: bool, shift: bool) -> Event {
    let modifiers = Modifiers {
        shift,
        ..Modifiers::NONE
    };
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    }
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn pointer_events_scale_to_ui_units_and_shift_is_kept() {
    let mut t = Translator::new(2.0);
    let out = t.translate(
        &[
            press(Pos2::new(100.0, 60.0), true, true),
            press(Pos2::new(100.0, 60.0), false, false),
        ],
        0.0,
        false,
    );
    assert_eq!(
        out,
        vec![
            UiEvent::Move { x: 50.0, y: 30.0 },
            UiEvent::Press {
                button: Button::Left,
                shift: true
            },
            UiEvent::Move { x: 50.0, y: 30.0 },
            UiEvent::Release {
                button: Button::Left
            },
        ]
    );
}

#[test]
fn second_quick_click_becomes_double_click_only_when_close_in_time_and_place() {
    let mut t = Translator::new(1.0);
    let p = Pos2::new(10.0, 10.0);
    let has_double = |v: &[UiEvent]| v.iter().any(|e| matches!(e, UiEvent::DoubleClick { .. }));
    assert!(!has_double(&t.translate(
        &[press(p, true, false)],
        1.0,
        false
    )));
    assert!(has_double(&t.translate(
        &[press(p, true, false)],
        1.2,
        false
    )));
    assert!(
        !has_double(&t.translate(&[press(p, true, false)], 1.3, false)),
        "双击后重新计数"
    );
    assert!(!has_double(&t.translate(
        &[press(Pos2::new(90.0, 90.0), true, false)],
        1.4,
        false
    )));
    assert!(!has_double(&t.translate(
        &[press(Pos2::new(90.0, 90.0), true, false)],
        2.5,
        false
    )));
}

#[test]
fn keys_map_and_typing_mode_turns_letters_into_text() {
    let mut t = Translator::new(1.0);
    assert_eq!(
        t.translate(&[key(Key::E), key(Key::Num3), key(Key::Escape)], 0.0, false),
        vec![
            UiEvent::Key(mw_ui::Key::Inventory),
            UiEvent::Key(mw_ui::Key::Number(3)),
            UiEvent::Key(mw_ui::Key::Escape),
        ]
    );
    let typed = t.translate(
        &[key(Key::E), Event::Text("铜e".into()), key(Key::Backspace)],
        0.0,
        true,
    );
    assert_eq!(
        typed,
        vec![
            UiEvent::Char('铜'),
            UiEvent::Char('e'),
            UiEvent::Key(mw_ui::Key::Backspace)
        ]
    );
}

#[test]
fn wheel_down_is_positive_scroll() {
    let mut t = Translator::new(1.0);
    let wheel = |y| Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        phase: egui::TouchPhase::Move,
        delta: egui::vec2(0.0, y),
        modifiers: Modifiers::NONE,
    };
    assert_eq!(
        t.translate(&[wheel(-1.0)], 0.0, false),
        vec![UiEvent::Scroll(1)]
    );
    assert_eq!(
        t.translate(&[wheel(2.0)], 0.0, false),
        vec![UiEvent::Scroll(-2)]
    );
}

#[test]
fn inventory_paints_slots_icons_and_text_into_egui_shapes() {
    let (items, recipes) = builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    player.inv.set(
        0,
        Some(mw_items::ItemStack::new(items.id("gear").unwrap(), 5)),
    );
    let mut ui = Ui::new((480.0, 300.0), Settings::default());
    ui.open_inventory(false);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);
    let ctx = egui::Context::default();
    let out = ctx.run_ui(RawInput::default(), |root| {
        let ctx = root.ctx();
        let painter = ctx.layer_painter(egui::LayerId::background());
        paint(&painter, &list, 2.0, egui::Vec2::ZERO, &FlatIcons);
    });
    assert!(out.shapes.len() > list.cmds.len(), "图标会展开成多个图形");
    let texts = out
        .shapes
        .iter()
        .filter(|s| matches!(s.shape, egui::Shape::Text(_)))
        .count();
    assert_eq!(texts, list.texts().count());
}

mod pack {
    use std::path::PathBuf;

    use egui::{Context, LayerId, Pos2, Rect, Shape, Vec2};
    use mw_sandbox::builtin;
    use mw_uipaint::{IconSource, PackIcons};

    fn default_pack() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default")
    }

    fn shapes_for(icons: &PackIcons, item: mw_items::ItemId) -> Vec<Shape> {
        let ctx = Context::default();
        let out = ctx.run_ui(Default::default(), |root| {
            let ctx = root.ctx();
            let painter = ctx.layer_painter(LayerId::background());
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(32.0));
            icons.paint(&painter, rect, item, egui::Color32::RED);
        });
        out.shapes.into_iter().map(|s| s.shape).collect()
    }

    /// 默认包里实际有贴图文件的物品数。包里没有贴图的物品用平面图标。
    fn with_icon_file(items: &mw_items::ItemRegistry) -> usize {
        items
            .ids()
            .filter(|&i| {
                let name = items.get(i).icon_name();
                default_pack()
                    .join(format!("textures/item/{name}.png"))
                    .is_file()
            })
            .count()
    }

    /// 把每个物品的图标都用一次。
    fn read_all(icons: &PackIcons, items: &mw_items::ItemRegistry) {
        items.ids().for_each(|id| {
            icons.has(id);
        });
    }

    #[test]
    fn default_pack_icons_load_and_missing_ones_fall_back() {
        let (items, _) = builtin().unwrap();
        let ctx = Context::default();
        let icons = PackIcons::load(&ctx, &[default_pack()], &items);
        read_all(&icons, &items);
        let problems = icons.take_problems();
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(icons.loaded(), with_icon_file(&items));
        let textured = |key: &str| {
            shapes_for(&icons, items.id(key).unwrap())
                .iter()
                .any(|s| matches!(s, Shape::Mesh(_)))
        };
        assert!(
            textured("coal")
                && textured("gear")
                && textured("copper_ingot")
                && textured("iron_ingot")
        );
        let none = PackIcons::load(&ctx, &[], &items);
        let log = items.id("log").unwrap();
        assert!(
            !shapes_for(&none, log)
                .iter()
                .any(|s| matches!(s, Shape::Mesh(_))),
            "没有图标的物品用平面图标"
        );
        assert!(!shapes_for(&none, log).is_empty());
    }

    #[test]
    fn later_pack_overrides_and_broken_files_fall_back_with_a_report() {
        let (items, _) = builtin().unwrap();
        let dir = std::env::temp_dir().join(format!("mw-pack-test-{}", std::process::id()));
        let tex = dir.join("textures/item");
        std::fs::create_dir_all(&tex).unwrap();
        std::fs::write(tex.join("coal.png"), b"not a png").unwrap();
        std::fs::copy(
            default_pack().join("textures/item/iron_ingot.png"),
            tex.join("copper_ingot.png"),
        )
        .unwrap();
        let ctx = Context::default();
        let icons = PackIcons::load(&ctx, &[default_pack(), dir.clone()], &items);
        read_all(&icons, &items);
        let problems = icons.take_problems();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("coal.png"));
        assert_eq!(
            icons.loaded(),
            with_icon_file(&items),
            "损坏的覆盖图标退回前一个包里的同名图标"
        );
        let none = PackIcons::load(&ctx, &[], &items);
        read_all(&none, &items);
        assert_eq!(none.loaded(), 0);
    }
}
