//! A removed or unpowered camera pushes an alert with its picture.

use mw_camera::{Blocks, Facing, Frame, Scene, Volume};
use mw_console_gateway::{AlertKind, CameraBoard, CameraHub, CameraInfo, CameraSample};
use std::sync::Arc;

fn sample(x: i32, powered: bool) -> CameraSample {
    CameraSample {
        info: CameraInfo {
            id: x.to_string(),
            name: format!("cam{x}"),
            pos: [x, 64, 0],
            powered,
        },
        volume: Volume::new([x, 64, 0], Facing::North, 8),
        last_on_ms: 0,
    }
}

fn board() -> (Arc<CameraBoard>, CameraHub) {
    let board = Arc::new(CameraBoard::default());
    board.set_allowed(|a| a == 7);
    let hub = CameraHub::new(board.clone());
    (board, hub)
}

fn publish(board: &CameraBoard, hub: &CameraHub, t: u64, list: &[CameraSample]) {
    board.publish(hub, t, list, |_| 1, |_| Scene::default());
}

#[test]
fn removal_and_power_loss_raise_alerts_with_a_picture() {
    let (board, hub) = board();
    publish(&board, &hub, 100, &[sample(1, true), sample(2, false)]);
    assert!(hub.alerts(7, 0).is_empty(), "开局没有电的不算断电");
    publish(&board, &hub, 200, &[sample(1, false), sample(2, false)]);
    publish(&board, &hub, 300, &[sample(1, false)]);
    let all = hub.alerts(7, 0);
    let kinds: Vec<_> = all
        .iter()
        .map(|a| (a.kind, a.id.as_str(), a.game_ms))
        .collect();
    assert_eq!(
        kinds,
        [
            (AlertKind::PowerLost, "1", 200),
            (AlertKind::Removed, "2", 300)
        ]
    );
    assert_eq!(hub.alerts(7, all[0].seq).len(), 1);
    assert!(hub.alerts(8, 0).is_empty(), "看不了监控的账号收不到");
    let frame = Frame::decode(&all[1].frame).unwrap();
    let view = frame.view.expect("告警带画面");
    assert!(matches!(view.blocks, Blocks::Runs(ref r) if !r.is_empty()));
}

#[test]
fn flickering_power_is_reported_once_per_quiet_period() {
    let (board, hub) = board();
    let mut t = 0;
    let mut flick = |board: &CameraBoard, at: u64| {
        publish(board, &hub, at, &[sample(1, true)]);
        publish(board, &hub, at + 1, &[sample(1, false)]);
        t = at;
        hub.alerts(7, 0).len()
    };
    assert_eq!(flick(&board, 1_000), 1);
    assert_eq!(flick(&board, 2_000), 1);
    assert_eq!(flick(&board, 12_000), 2);
}
