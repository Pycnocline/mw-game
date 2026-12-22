use super::*;

fn items() -> ItemRegistry {
    mw_play::default_items().unwrap().0
}

fn device(x: i32, label: &str) -> Device {
    Device {
        at: BlockPos::new(x, 2, 3),
        block: "储物箱".into(),
        saved: label.into(),
        label: label.into(),
    }
}

const PROGRAM_TEXT: &str = "每 1 秒\n  从 铁料箱 到 成品箱 只要 名称含 \"矿\"\n结束\n";

#[test]
fn saving_sends_new_names_and_the_program_as_luau() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        text: PROGRAM_TEXT.into(),
        devices: vec![device(1, "铁料箱"), device(2, "")],
        ..Panel::default()
    };
    panel.devices[1].label = " 成品箱 ".into();
    panel.save(&names);
    assert_eq!(panel.out.len(), 2);
    assert_eq!(panel.out[0], "ctl:name:2,2,3:成品箱");
    assert!(panel.out[1].starts_with("ctl:program:every(1, function()"));
    assert_eq!(panel.message, Some(tr("ui.controller.saved")));
}

#[test]
fn a_name_no_block_carries_is_reported() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        text: PROGRAM_TEXT.into(),
        devices: vec![device(1, "铁料箱")],
        ..Panel::default()
    };
    panel.save(&names);
    let want = tr_args("ui.controller.missing", &[("names", "成品箱")]);
    assert_eq!(panel.message, Some(want));
}

#[test]
fn switching_keeps_text_that_cannot_be_read() {
    let items = items();
    let names = ItemNames::new(&items);
    let mut panel = Panel {
        text: "每 0 秒".into(),
        ..Panel::default()
    };
    panel.switch(true, &names);
    assert!(!panel.luau);
    assert_eq!(panel.text, "每 0 秒");
    assert!(panel.message.is_some());

    panel.text = PROGRAM_TEXT.into();
    panel.switch(true, &names);
    assert!(panel.luau && panel.text.starts_with("every(1"));
    panel.switch(false, &names);
    assert!(panel.text.starts_with("每 1 秒"));
}
