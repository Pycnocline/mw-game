use super::*;
use mw_items::{ItemStack, Kind};

fn items() -> ItemRegistry {
    let rows: Vec<String> = ["a", "b", "c"]
        .iter()
        .map(|k| format!(r#"{{"key":"{k}","name":"{k}","category":"material"}}"#))
        .collect();
    ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, rows.join(","))).unwrap()
}

fn at(s: &mut PatternScreen, r: Rect, items: &ItemRegistry) {
    let ev = UiEvent::Move {
        x: r.x + 2.0,
        y: r.y + 2.0,
    };
    s.event(&ev, items);
}

fn press(s: &mut PatternScreen, items: &ItemRegistry) -> Vec<UiAction> {
    let ev = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    s.event(&ev, items)
}

#[test]
fn picked_item_goes_into_a_cell_and_the_wheel_sets_its_count() {
    let items = items();
    let mut s = PatternScreen::new((1280.0, 720.0), &items, PatternStatus::default());
    let r = s.mode_rect();
    at(&mut s, r, &items);
    press(&mut s, &items);
    assert!(s.cells().processing);
    let r = s.pick_rect(0);
    at(&mut s, r, &items);
    press(&mut s, &items);
    let r = s.input_rect(4);
    at(&mut s, r, &items);
    assert_eq!(press(&mut s, &items).len(), 1);
    s.event(&UiEvent::Scroll(-1), &items);
    assert_eq!(s.cells().inputs[4].unwrap().1, 2);
}

#[test]
fn a_looked_up_machine_recipe_fills_a_processing_pattern() {
    let items = items();
    let mut s = PatternScreen::new((1280.0, 720.0), &items, PatternStatus::default());
    let recipe = Recipe {
        id: "t".into(),
        station: "press".into(),
        kind: Kind::Process {
            inputs: vec![ItemStack::new(ItemId(1), 3)],
            time_ms: 100,
            energy: 1,
        },
        output: ItemStack::new(ItemId(2), 4),
    };
    s.fill_recipe(&recipe);
    assert!(s.cells().processing);
    assert_eq!(s.cells().inputs[0], Some((1, 3)));
    assert_eq!(s.cells().outputs[0], Some((2, 4)));
}
