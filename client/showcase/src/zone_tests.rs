//! 单个分区的搭建与读档核对，不跑整套展示世界。

use super::*;

#[test]
fn vacuum_zone_keeps_its_filter_and_contents_after_reopen() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-vacuum-zone-{}", std::process::id()));
    std::fs::create_dir(&world).map_err(|e| e.to_string())?;
    let run = || {
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        let mut report = vacuum::build(&mut game)?;
        game.save()?;
        drop(game);
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        report.lines.push(vacuum::verify(&mut game)?);
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(!report.failed(), "{:?}", report.lines);
    Ok(())
}

#[test]
fn drawers_zone_keeps_its_capacity_and_contents_after_reopen() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-drawers-zone-{}", std::process::id()));
    std::fs::create_dir(&world).map_err(|e| e.to_string())?;
    let run = || {
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        let mut report = drawers::build(&mut game)?;
        game.save()?;
        drop(game);
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        report.lines.extend(drawers::verify(&mut game, "读档后：")?);
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(!report.failed(), "{:?}", report.lines);
    assert_eq!(report.lines.len(), 7, "{:?}", report.lines);
    Ok(())
}

#[test]
fn drawer_hub_zone_feeds_only_cabinets_in_reach() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-hub-zone-{}", std::process::id()));
    std::fs::create_dir(&world).map_err(|e| e.to_string())?;
    let run = || {
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        let report = drawer_hub::build(&mut game)?;
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(!report.failed(), "{:?}", report.lines);
    Ok(())
}

#[test]
fn magic_zone_runs_and_keeps_its_results_after_reopen() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-magic-zone-{}", std::process::id()));
    std::fs::create_dir(&world).map_err(|e| e.to_string())?;
    let run = || {
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        let mut report = mw_showcase::magic::build(&mut game)?;
        game.save()?;
        drop(game);
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        report.lines.extend(mw_showcase::magic::verify(&mut game)?);
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(!report.failed(), "{:?}", report.lines);
    assert!(
        !report.lines.iter().any(|l| l.contains("FAIL")),
        "{:?}",
        report.lines
    );
    Ok(())
}

#[test]
fn vault_zone_can_take_orders_after_reopen() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-vault-zone-{}", std::process::id()));
    std::fs::create_dir(&world).map_err(|e| e.to_string())?;
    let run = || {
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        let mut report = mw_showcase::vault::build(&mut game)?;
        game.save()?;
        drop(game);
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        report.lines.push(mw_showcase::vault::verify(&mut game)?);
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(
        !report.lines.iter().any(|l| l.contains("FAIL")),
        "{:?}",
        report.lines
    );
    Ok(())
}

#[test]
fn nuclear_zone_generates_power_and_keeps_running_after_reopen() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-nuclear-zone-{}", std::process::id()));
    std::fs::create_dir(&world).map_err(|e| e.to_string())?;
    let run = || {
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        let mut report = nuclear::build(&mut game)?;
        // 整套展示世界里，别的分区还要忙很久才存盘：这段时间厂区不在加载范围里，大堆芯会自动停堆。
        ctx::goto(&mut game, nuclear::CENTER.offset([600, 1, 600]))?;
        ctx::advance_ms(&mut game, 600_000);
        game.save()?;
        drop(game);
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        report.lines.extend(nuclear::verify(&mut game)?);
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(!report.failed(), "{:?}", report.lines);
    Ok(())
}
