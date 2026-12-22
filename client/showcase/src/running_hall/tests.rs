//! 样板厂房逐座试搭。

use super::*;

/// 搭出来就能成形、达标、出货，路上也真有车；搬空成品后还会接着出。
#[test]
fn every_sample_runs_and_carts_are_on_the_move() {
    for sample in ALL {
        let name = format!("mw-hall-{}-{}", sample.id, std::process::id());
        let dir = std::env::temp_dir().join(name);
        let mut game = crate::campus::open(&dir).unwrap();
        let report = sample.build(&mut game).unwrap();
        assert!(!report.failed(), "{report:?}");
        let mut most = 0;
        for _ in 0..20 {
            advance_ms(&mut game, 500);
            most = most.max(game.carts().len());
        }
        assert!(most > 0, "{report:?}");
        let lines = sample.verify(&mut game).unwrap();
        assert!(lines.iter().all(|l| l.starts_with("ok")), "{lines:?}");
        drop(game);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
