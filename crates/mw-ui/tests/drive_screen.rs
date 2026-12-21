use mw_items::ItemRegistry;
use mw_ui::{Button, DrawList, DriveDisk, DriveScreen, Key, Rect, UiAction, UiEvent};

fn disk(used: u64) -> DriveDisk {
    DriveDisk {
        item: 0,
        name: "16k存储磁盘".into(),
        used,
        cap: 16_000,
        fluid: false,
    }
}

fn screen() -> DriveScreen {
    DriveScreen::new(
        (800.0, 600.0),
        vec![Some(disk(1_005)), None, Some(disk(3_000))],
    )
}

fn click_at(s: &mut DriveScreen, r: Rect) -> Vec<UiAction> {
    s.event(&UiEvent::Move {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    });
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn filled_slots_eject_and_empty_slots_ask_to_insert() {
    let mut s = screen();
    assert_eq!(s.disks().len(), 8, "short lists are padded to eight bays");
    assert_eq!(
        {
            let r = s.slot_rect(0);
            click_at(&mut s, r)
        },
        vec![UiAction::DriveEject { slot: 0 }]
    );
    assert_eq!(
        {
            let r = s.slot_rect(1);
            click_at(&mut s, r)
        },
        vec![UiAction::DriveInsert { slot: 1 }]
    );
    assert_eq!(
        {
            let r = s.slot_rect(7);
            click_at(&mut s, r)
        },
        vec![UiAction::DriveInsert { slot: 7 }]
    );
    assert!(click_at(&mut s, Rect::new(0.0, 0.0, 4.0, 4.0)).is_empty());
    assert_eq!(s.event(&UiEvent::Key(Key::Escape)), vec![UiAction::Closed]);
}

#[test]
fn totals_and_hover_tip_show_stored_amounts() {
    let mut s = screen();
    assert_eq!(s.totals(), (4_005, 32_000));
    let items = ItemRegistry::default();
    let mut out = DrawList::default();
    s.draw(&items, &mut out);
    assert!(out.texts().any(|t| t == "4K / 32K"));
    let r = s.slot_rect(0);
    s.event(&UiEvent::Move {
        x: r.x + 4.0,
        y: r.y + 4.0,
    });
    let mut hover = DrawList::default();
    s.draw(&items, &mut hover);
    assert!(hover
        .texts()
        .any(|t| t.contains("1,005") && t.contains("16,000")));
}
