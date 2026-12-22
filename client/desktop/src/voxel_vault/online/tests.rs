//! 联机终端页：服务端内容到了才开窗，页面动作只发命令。

use super::*;
use mw_net::RemoteLine;
use mw_player::FrameInput;
use mw_stream::StreamConfig;

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(None, 2026, cfg).unwrap()
}

#[test]
fn online_terminal_opens_on_reply_and_takes_by_command() {
    let mut g = game();
    g.frame(&FrameInput::default(), 0.016);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.set_online(true);
    let pos = BlockPos::new(1, 2, 3);
    vui.open_requested_terminal(&mut g, Some(pos));
    assert_eq!(vui.take_vault_request(), Some(pos));
    assert_eq!(vui.online_vault_pos(), None, "内容没到，页面不开");
    let view = TerminalView {
        lines: vec![RemoteLine {
            key: "plank".into(),
            fluid: false,
            count: 8,
            craftable: false,
        }],
        ..TerminalView::default()
    };
    vui.adopt_remote_vault(&g, pos, Some(view), true);
    assert_eq!(vui.online_vault_pos(), Some(pos));
    let key = g.items().id("plank").unwrap().0;
    let take = UiAction::VaultTake {
        fluid: false,
        key,
        amount: 5,
    };
    assert!(vui.online_vault_action(&g, &take));
    assert_eq!(
        vui.take_vault_ops(),
        vec![(
            [1, 2, 3],
            VaultOp::Take {
                item: "plank".into(),
                qty: 5
            }
        )]
    );
    vui.adopt_remote_vault(&g, pos, None, false);
    assert_eq!(vui.online_vault_pos(), None, "终端没了就关页");
}
