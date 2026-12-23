//! 开关与存档标记怎样决定用哪种单机，以及新建、复制、重开的整条路。
use super::*;
use mw_net::{SessionEvent, SessionState};
use mw_stream::StreamConfig;
use std::time::Duration;

fn small() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    }
}

fn budget() -> mw_play::ThreadBudget {
    super::super::pacing::requested_view(&Default::default()).0
}

/// 旧单机新建一个世界，没有存过盘。
fn classic(dir: &Path) -> VoxelGame {
    super::super::open::open_game_with_progress(
        &Default::default(),
        Some(dir.to_owned()),
        5,
        small(),
        mw_play::WorldProfile::stable(),
        None,
        budget(),
        None,
        &mut |_| {},
    )
    .unwrap()
}

fn enter(dir: &Path) -> Hosted {
    let (_game, hosted, _) = open(dir.to_owned(), &Default::default(), small(), budget()).unwrap();
    let start = Instant::now();
    loop {
        for event in hosted.session.poll_events() {
            match event {
                SessionEvent::Spawn { .. } => return hosted,
                SessionEvent::StateChanged(SessionState::Disconnected { reason }) => {
                    panic!("进不去：{reason}")
                }
                SessionEvent::HandshakeRejected { mismatch, .. } => panic!("进不去：{mismatch}"),
                _ => {}
            }
        }
        assert!(start.elapsed() < Duration::from_secs(20), "没有出生");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_switch_is_for_new_worlds_and_old_ones_are_only_copied() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    assert_eq!(route(None, true), Route::Classic);
    assert_eq!(route(Some(&dir), false), Route::Classic);
    assert_eq!(route(Some(&dir), true), Route::Create(dir.clone()));

    let mut game = classic(&dir);
    game.save().unwrap();
    drop(game);
    assert_eq!(route(Some(&dir), false), Route::Classic);
    assert_eq!(route(Some(&dir), true), Route::Copy(dir.clone()));

    let before = std::fs::read(dir.join("world.txt")).unwrap();
    let (twin, _) = copy(&dir).unwrap();
    assert_eq!(std::fs::read(dir.join("world.txt")).unwrap(), before);
    // 副本归本地宿主，关掉开关也一样。
    assert_eq!(route(Some(&twin), false), Route::Hosted(twin.clone()));
    let Hosted { session, host } = enter(&twin);
    assert_eq!(host.close(Some(session), None), []);
}

#[test]
fn a_world_made_by_the_usual_flow_opens_in_the_local_host_twice() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("w");
    hand_over(classic(&dir), &dir).unwrap();
    assert_eq!(route(Some(&dir), false), Route::Hosted(dir.clone()));
    for stamp in [1, 2] {
        let Hosted { session, host } = enter(&dir);
        let backup = Some(Backup { stamp, keep: KEEP });
        assert_eq!(host.close(Some(session), backup), []);
        assert!(dir.join(format!("backups/b.{stamp}/world.txt")).exists());
    }
}
