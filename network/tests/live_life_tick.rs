//! 服务端体征与饮食推进：只依赖游戏时间，与每刻步长无关；落盘、重启与崩溃重放后状态一致。
//! 期望值按双层饱食与活动消耗规则手推：受伤已过 4000 ms 的记录立即可回，满饱食+饱和度每 500 ms 快回 1 点，
//! 饱和度耗尽后饱食 >= 18 时每 4000 ms 常规回 1 点，每个整游戏秒提交一次（体征与饮食各加一次修订）。

use anyhow::Result;
use mw_network::identity::Identity;
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::{crash, Up};
use support::life::start_with;
use support::life::{
    diet_on_disk, find, grants, health_on_disk, make_save, seed_diet, seed_vitals,
};

async fn up(dir: &Path, id: &Identity, tick_ms: u32) -> Result<Up> {
    Ok(start_with(dir, id, grants(false)?, |c| c.tick_ms = tick_ms)
        .await?
        .0)
}

/// 先让玩家在线并立基线，再推进 `total` 游戏毫秒，期间不时有动静保持在线。
async fn run(u: &Up, tick_ms: u64, total: u64) -> Result<()> {
    for i in 0..total / tick_ms {
        if i % 50 == 0 {
            find(&u.client, "berry").await?;
        }
        u.auth.tick()?;
    }
    Ok(())
}

fn fresh(home: &Path, name: &str) -> Result<(std::path::PathBuf, mw_world::Registry)> {
    let dir = home.join(name);
    let blocks = make_save(&dir)?;
    seed_diet(&dir, &blocks, 0, "standard 20")?;
    seed_vitals(&dir, &blocks, 10)?;
    Ok((dir, blocks))
}

#[tokio::test]
async fn regen_and_hunger_follow_game_time_whatever_the_step() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut seen = Vec::new();
    for (name, tick_ms) in [("a", 250u32), ("b", 1000)] {
        let (dir, blocks) = fresh(home.path(), name)?;
        let u = up(&dir, &id, tick_ms).await?;
        find(&u.client, "berry").await?;
        let step = u64::from(tick_ms);
        run(&u, step, step).await?; // 立基线
        run(&u, step, 8000).await?;
        u.auth.save_at_boundary(&dir)?;
        // 前 2 秒快回（10 -> 12 -> 14），随后常规回血（14 -> 15）。
        let (rev8, diet8) = diet_on_disk(&dir, &blocks)?;
        assert_eq!((health_on_disk(&dir, &blocks)?, rev8), (15, 8), "{tick_ms}");
        assert!(diet8.starts_with("standard "));
        run(&u, step, 232_000).await?;
        u.auth.save_at_boundary(&dir)?;
        let (rev, diet) = diet_on_disk(&dir, &blocks)?;
        // 回血烧干饱和度与饱食度至 16（低于 18 停止回血），两种步长逐字相同。
        assert_eq!((health_on_disk(&dir, &blocks)?, rev), (16, 240));
        assert!(diet.starts_with("standard 16"), "{diet}");
        seen.push((diet8, diet));
        u.handle.abort();
    }
    assert_eq!(seen[0], seen[1], "两种步长的饮食状态逐字相同");
    Ok(())
}

#[tokio::test]
async fn a_crash_replays_the_ticks_and_a_restart_keeps_the_state() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (dir, blocks) = fresh(home.path(), "c")?;
    let u = up(&dir, &id, 250).await?;
    find(&u.client, "berry").await?;
    run(&u, 250, 250).await?;
    run(&u, 250, 8000).await?;
    crash(u).await;

    // 没有边界存档，八个整秒的推进只在日志里：重放后与不崩溃一样。
    let u = up(&dir, &id, 250).await?;
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(health_on_disk(&dir, &blocks)?, 15);
    let (rev, diet) = diet_on_disk(&dir, &blocks)?;
    assert_eq!(rev, 8);
    assert!(diet.starts_with("standard "), "{diet}");
    crash(u).await;

    // 边界之后再崩溃：已含的记录不再重放，状态不变；重启后的新玩家活动从新基线起算，不补停机的时间。
    let u = up(&dir, &id, 250).await?;
    assert_eq!(find(&u.client, "berry").await?.1, 0);
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(
        (
            health_on_disk(&dir, &blocks)?,
            diet_on_disk(&dir, &blocks)?.0
        ),
        (15, 8)
    );
    u.handle.abort();
    Ok(())
}
