//! 核电站样板厂区：搭出来发电，走远很久、存档重读后还能接着发。

use crate::{campus, ctx, nuclear};

#[test]
fn nuclear_zone_generates_power_and_keeps_running_after_reopen() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-nuclear-zone-{}", std::process::id()));
    let run = || {
        let mut game = campus::open(&world)?;
        let mut report = nuclear::build(&mut game)?;
        // 走到厂区不在加载范围的地方久留，大堆芯会自动停堆，回来后要能恢复。
        ctx::goto(&mut game, nuclear::CENTER.offset([600, 1, 600]))?;
        ctx::advance_ms(&mut game, 600_000);
        game.save()?;
        drop(game);
        let mut game = campus::open(&world)?;
        report.lines.extend(nuclear::verify(&mut game)?);
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(!report.failed(), "{:?}", report.lines);
    Ok(())
}
