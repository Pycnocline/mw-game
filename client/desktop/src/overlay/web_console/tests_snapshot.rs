//! 单机游戏线程拍出的快照能装进预演。

use super::*;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockRegistry;

#[test]
fn a_snapshot_of_the_running_game_loads_into_a_rehearsal() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(7, cfg).unwrap();
    let web = WebConsole::start(0, None).unwrap();
    for _ in 0..60 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    let p = game.player().body.pos;
    let at = mw_world::BlockPos::new(
        p.x.floor() as i32 + 2,
        p.y.floor() as i32,
        p.z.floor() as i32,
    );
    let former = game.registry().lookup("base:former_t1").unwrap();
    super::tests_orders::place(&mut game, at, former);
    for _ in 0..10 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    let orders = web.orders.clone();
    let asked = std::thread::spawn(move || orders.snapshot());
    let t0 = Instant::now();
    while !asked.is_finished() && t0.elapsed() < Duration::from_secs(10) {
        web.run_orders(&mut game);
        std::thread::sleep(Duration::from_millis(5));
    }
    let bytes = asked.join().unwrap().unwrap();
    let snap = mw_rehearsal::Snapshot::decode(&bytes).unwrap();
    let mut preview = mw_rehearsal::Rehearsal::load(&snap).unwrap();
    preview.run(1_000, 50).unwrap();
    let report = preview.report();
    assert!(
        report
            .machines
            .iter()
            .any(|m| m.pos == [at.x, at.y, at.z] && m.block == "base:former_t1"),
        "{report:?}"
    );
}
