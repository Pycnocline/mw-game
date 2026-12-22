//! 服务端开门与睡觉：开门走地形域（上下两半同一次提交），睡觉绑定重生点并在夜晚跳到日出；
//! 同号重放回原回执，被拒不改状态，崩溃后由日志重放。期望值按规则手推，不取自实现。
//!
//! 规则：日出在 6 点；夜晚是 18 点（日落）到次日 6 点；睡觉重生点在床顶中心 (床 x+0.5, y+1, z+0.5)。

use anyhow::Result;
use mw_network::{
    authority::{hash_ticket, AuthorityCommand, CommandReceipt, LiveClient},
    identity::Identity,
    trust::Trust,
    Mode,
};
use mw_sandbox::doors::*;
use mw_session::{OpId, PlayerId};
use mw_world::ChunkPos;
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::{crash, Up};
use support::life::{block_on_disk, grants, make_save, start_with, BED, DOOR, FAR_DOOR, FIRE};
use support::stored_player;

async fn up(dir: &Path, id: &Identity) -> Result<Up> {
    Ok(start_with(dir, id, grants(true)?, |_| ()).await?.0)
}

async fn door(c: &LiveClient, op: u64, lower: [i32; 3], rev: u64) -> Result<CommandReceipt> {
    let cmd = AuthorityCommand::Door {
        lower,
        expect_chunk_rev: rev,
    };
    Ok(c.submit_command(Mode::Tcp, OpId(op), &cmd).await?.1)
}

async fn sleep(c: &LiveClient, op: u64, bed: [i32; 3], mode: Mode) -> Result<CommandReceipt> {
    let cmd = AuthorityCommand::Sleep { bed };
    Ok(c.submit_command(mode, OpId(op), &cmd).await?.1)
}

async fn say(c: &LiveClient, op: u64, line: &str) -> Result<String> {
    Ok(c.submit_server_command(Mode::Tcp, OpId(op), line)
        .await?
        .1
        .message)
}

fn state(dir: &Path, blocks: &mw_world::Registry, at: [i32; 3]) -> Result<String> {
    block_on_disk(dir, blocks, at)
}

fn above(p: [i32; 3]) -> [i32; 3] {
    [p[0], p[1] + 1, p[2]]
}

#[tokio::test]
async fn a_door_toggles_both_halves_in_one_commit_and_replays_the_same_receipt() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let c = &u.client;

    let open = door(c, 2, DOOR, 0).await?;
    // 上下两格各一次地形写入，累计放置数 0 → 2。
    assert_eq!((open.chunk, open.placements), (ChunkPos::new(0, 0, 0), 2));
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(state(&dir, &blocks, DOOR)?, WOODEN_DOOR_LOWER_OPEN);
    assert_eq!(state(&dir, &blocks, above(DOOR))?, WOODEN_DOOR_UPPER_OPEN);
    // 同号重试：原回执，门不会再关回去。
    let again = c.submit_command(
        Mode::Quic,
        OpId(2),
        &AuthorityCommand::Door {
            lower: DOOR,
            expect_chunk_rev: 0,
        },
    );
    assert_eq!(again.await?.1, open);
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(state(&dir, &blocks, DOOR)?, WOODEN_DOOR_LOWER_OPEN);
    // 新操作号再点一次：关上，修订加一、放置数 2 → 4。
    let shut = door(c, 3, DOOR, 0).await?;
    assert_eq!((shut.revision, shut.placements), (open.revision + 1, 4));
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(state(&dir, &blocks, DOOR)?, WOODEN_DOOR_LOWER_CLOSED);
    assert_eq!(state(&dir, &blocks, above(DOOR))?, WOODEN_DOOR_UPPER_CLOSED);
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn refused_doors_change_nothing_and_stay_refused() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let c = &u.client;
    let cases = [
        (2, FAR_DOOR, 0),    // 太远
        (3, [5, 1, 5], 0),   // 空气
        (4, above(DOOR), 0), // 上半格不是下半
        (5, DOOR, 999),      // 客户端所见的区块修订过期
        (6, [3, 0, 3], 0),   // 石头
    ];
    for (op, at, rev) in cases {
        assert!(door(c, op, at, rev).await.is_err(), "{at:?} rev {rev}");
        assert!(door(c, op, at, rev).await.is_err(), "同号仍被拒");
    }
    let q = c
        .query_command(
            Mode::Tcp,
            OpId(5),
            &AuthorityCommand::Door {
                lower: DOOR,
                expect_chunk_rev: 999,
            },
        )
        .await?;
    assert_eq!(q, mw_network::authority::CommandOutcome::NotExecuted);
    u.auth.save_at_boundary(&dir)?;
    for d in [DOOR, FAR_DOOR] {
        assert_eq!(state(&dir, &blocks, d)?, WOODEN_DOOR_LOWER_CLOSED);
        assert_eq!(state(&dir, &blocks, above(d))?, WOODEN_DOOR_UPPER_CLOSED);
    }
    assert_eq!(u.auth.placements()?, 0, "没有任何地形写入");
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_crash_replays_the_door_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let open = door(&u.client, 2, DOOR, 0).await?;
    crash(u).await;

    let u = up(&dir, &id).await?;
    assert_eq!(door(&u.client, 2, DOOR, 0).await?, open, "原号得原回执");
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(state(&dir, &blocks, DOOR)?, WOODEN_DOOR_LOWER_OPEN);
    assert_eq!(state(&dir, &blocks, above(DOOR))?, WOODEN_DOOR_UPPER_OPEN);
    crash(u).await;
    // 边界之后再崩溃：已含的记录不再重放，门仍开着，没有被重放关上。
    let u = up(&dir, &id).await?;
    assert_eq!(door(&u.client, 2, DOOR, 0).await?, open);
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(state(&dir, &blocks, DOOR)?, WOODEN_DOOR_LOWER_OPEN);
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn sleeping_at_night_binds_the_bed_and_skips_to_sunrise_but_not_by_day() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let c = &u.client;

    // 白天：只绑定重生点，时间不动。
    assert_eq!(say(c, 1, "/time set 12").await?, "time now 12.00h");
    let by_day = sleep(c, 2, BED, Mode::Tcp).await?;
    assert_eq!(by_day.chunk, ChunkPos::new(0, 0, 0));
    assert_eq!(say(c, 3, "/time query").await?, "time is 12.00h");
    // 夜里 23 点：跳到 6 点日出，重生点仍绑在同一张床。
    say(c, 4, "/time set 23").await?;
    let by_night = sleep(c, 5, BED, Mode::Tcp).await?;
    assert_eq!(by_night.revision, by_day.revision + 1, "玩家修订各加一");
    assert_eq!(say(c, 6, "/time query").await?, "time is 6.00h");
    assert_eq!(
        sleep(c, 5, BED, Mode::Quic).await?,
        by_night,
        "同号回原回执"
    );
    assert_eq!(say(c, 7, "/time query").await?, "time is 6.00h");
    u.auth.save_at_boundary(&dir)?;
    let shard = stored_player(&dir, &blocks, 7)?;
    let spot = shard.respawn.expect("绑定了重生点");
    assert_eq!((spot.position, spot.bed), ([1.5, 2.0, 2.5], Some(BED)));
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_campfire_passes_the_night_without_binding_a_respawn_point() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    let c = &u.client;
    say(c, 1, "/time set 12").await?;
    sleep(c, 2, FIRE, Mode::Tcp).await?;
    assert_eq!(say(c, 3, "/time query").await?, "time is 12.00h");
    say(c, 4, "/time set 23").await?;
    sleep(c, 5, FIRE, Mode::Tcp).await?;
    assert_eq!(say(c, 6, "/time query").await?, "time is 6.00h");
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(stored_player(&dir, &blocks, 7)?.respawn, None);
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn refused_sleeps_and_other_online_players_never_skip_the_night() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let b: [u8; 32] = [44; 32];
    let mut g = grants(true)?;
    g.grant(hash_ticket(&b), PlayerId(8), 1, ChunkPos::new(0, 0, 0))?;
    let (u, addr) = start_with(&dir, &id, g, |_| ()).await?;
    let c = &u.client;
    // 不是床、空气、太远：被拒，不绑重生点。
    for (op, at) in [(1, [3, 0, 3]), (2, [5, 1, 5]), (3, [14, 1, 1])] {
        assert!(sleep(c, op, at, Mode::Tcp).await.is_err(), "{at:?}");
    }
    // 玩家 8 也在线：夜里 7 号睡觉只绑定，不替别人决定跳夜。
    let other = LiveClient::new(addr, Trust::Pinned(id.fingerprint()), b);
    other.fetch_inventory(Mode::Tcp).await?;
    say(c, 4, "/time set 23").await?;
    sleep(c, 5, BED, Mode::Tcp).await?;
    assert_eq!(say(c, 6, "/time query").await?, "time is 23.00h");
    u.auth.save_at_boundary(&dir)?;
    let spot = stored_player(&dir, &blocks, 7)?.respawn.expect("已绑定");
    assert_eq!(spot.bed, Some(BED));
    // 7 号还躺着：8 号也躺下，两人都睡了，跳到日出。
    sleep(&other, 1, BED, Mode::Tcp).await?;
    assert_eq!(say(c, 7, "/time query").await?, "time is 6.00h");
    // 天亮后记录作废：当晚重新睡，只有 8 号躺下不跳夜。
    say(c, 8, "/time set 23").await?;
    sleep(&other, 2, BED, Mode::Tcp).await?;
    assert_eq!(say(c, 9, "/time query").await?, "time is 23.00h");
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_crash_replays_the_bed_binding_and_the_night_skip() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    say(&u.client, 1, "/time set 23").await?;
    let slept = sleep(&u.client, 2, BED, Mode::Tcp).await?;
    crash(u).await;

    let u = up(&dir, &id).await?;
    assert_eq!(sleep(&u.client, 2, BED, Mode::Quic).await?, slept);
    assert_eq!(say(&u.client, 3, "/time query").await?, "time is 6.00h");
    u.auth.save_at_boundary(&dir)?;
    assert_eq!(
        stored_player(&dir, &blocks, 7)?.respawn.unwrap().bed,
        Some(BED)
    );
    u.handle.abort();
    Ok(())
}
