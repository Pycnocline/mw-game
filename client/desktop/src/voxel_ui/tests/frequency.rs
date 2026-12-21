//! 体素局右键入口与联机设置窗口。
use super::*;
use mw_play::{FrequencyWindow, POUCH};
use mw_ui::Screen;

#[test]
fn frequency_pouch_opens_from_the_hand_and_sends_only_window_commands_online() {
    let mut g = game();
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.ui.with_survival(|s| {
        let id = s.items.id("freq_pouch").unwrap();
        s.inv.inv.set(0, Some(mw_items::ItemStack::new(id, 1)));
    });
    vui.frame(
        &mut g,
        &FrameInput {
            slot_key: Some(0),
            use_pressed: true,
            ..Default::default()
        },
        0.016,
    );
    assert!(matches!(vui.ui.ui.screen, Screen::Frequency(_)));
    assert!(vui.take_actions().contains(&UiAction::Opened));
    let pos = [POUCH.x, POUCH.y, POUCH.z];
    assert!(vui.apply_frequency(&mut g, pos, "freq:tune:999".into()));
    let state = g
        .frequency_window(POUCH, vui.ui.items(), vui.ui.player().held())
        .unwrap();
    assert_eq!(
        (state.code, state.charge, state.stock),
        (999, Some(16), None)
    );
    vui.local.online = true;
    let reply = FrequencyWindow {
        code: 999,
        charge: Some(16),
        paired: true,
        stock: None,
    };
    vui.adopt_remote_machine(&g, POUCH, &reply.encode(), true)
        .unwrap();
    assert_eq!(vui.open_machine_pos(), Some(POUCH));
    assert!(vui.apply_frequency(&mut g, pos, "freq:open:999".into()));
    assert_eq!(
        vui.take_machine_cmds(),
        [MachineCmd {
            pos,
            kind: 6,
            item: "freq:open:999".into(),
            count: 1
        }]
    );
    assert_eq!(
        g.frequency_window(POUCH, vui.ui.items(), vui.ui.player().held())
            .unwrap()
            .charge,
        Some(16)
    );
}
