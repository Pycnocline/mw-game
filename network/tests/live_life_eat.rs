//! 服务端进食：饮食域核对能吃、玩家域扣一件，同一次提交；同号重放回原回执，被拒不改状态，
//! 饮食按玩家分片落盘，重启保留，崩溃后由日志重放。期望值按饮食规则手推，不取自实现。
//!
//! 规则：标准强度饱腹条上限 20，莓果饱足 3，烤肉饱足 6，满了不能吃；每吃一次饮食稳定修订加一。

use anyhow::Result;
use mw_network::{
    authority::{AuthorityCommand, CommandOutcome, CommandReceipt},
    identity::Identity,
    Mode,
};
use mw_session::OpId;
use mw_world::ChunkPos;

#[allow(dead_code)]
mod support;
use support::death::{crash, Up};
use support::give;
use support::life::{diet_on_disk, find, grants, make_save, seed_diet, start_with};

async fn up(dir: &std::path::Path, id: &Identity) -> Result<Up> {
    Ok(start_with(dir, id, grants(false)?, |_| ()).await?.0)
}

async fn eat(up: &Up, op: u64, item: &str, mode: Mode) -> Result<CommandReceipt> {
    let (slot, _) = find(&up.client, item).await?;
    let cmd = AuthorityCommand::Eat {
        slot: slot.unwrap_or(30),
    };
    Ok(up.client.submit_command(mode, OpId(op), &cmd).await?.1)
}

fn receipt(revision: u64) -> CommandReceipt {
    CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision,
        placements: 0,
    }
}

#[tokio::test]
async fn eating_takes_one_item_feeds_by_its_satiety_and_replays_the_same_receipt() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_diet(&dir, &blocks, 4, "standard 10")?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    give(&u.client, 1, "berry", 2).await?;
    give(&u.client, 2, "roast_meat", 1).await?;

    // 莓果 +3：饱腹 10 → 13，背包 2 → 1，饮食稳定修订 4 → 5。
    let first = eat(&u, 3, "berry", Mode::Tcp).await?;
    assert_eq!(first, receipt(5));
    assert_eq!(find(&u.client, "berry").await?.1, 1);
    // 同一操作号换传输重试：原回执，背包与饮食都不再变。
    assert_eq!(eat(&u, 3, "berry", Mode::Quic).await?, first);
    assert_eq!(find(&u.client, "berry").await?.1, 1);
    u.auth.save_at_boundary(&dir)?;
    let (rev, text) = diet_on_disk(&dir, &blocks)?;
    assert_eq!(rev, 5);
    assert!(text.starts_with("standard 13"), "{text}");

    // 未满进食时长（1600 ms）就再次发送不同操作号的进食命令应被拒绝。
    assert!(eat(&u, 99, "roast_meat", Mode::Tcp).await.is_err());
    assert_eq!(find(&u.client, "roast_meat").await?.1, 1);
    for _ in 0..40 {
        u.auth.tick()?;
    }

    // 等待 40×50 ms = 2000 ms 推进了 2 个体征整秒格，饮食修订由 5 升至 7；
    // 烤肉 +6：13 → 19，修订 7 → 8；再等待 2000 ms（8 → 10）后吃莓果 +3 封顶在 20，修订 10 → 11。
    assert_eq!(eat(&u, 4, "roast_meat", Mode::Tcp).await?, receipt(8));
    for _ in 0..40 {
        u.auth.tick()?;
    }
    assert_eq!(eat(&u, 5, "berry", Mode::Tcp).await?, receipt(11));
    assert_eq!(find(&u.client, "berry").await?.1, 0);
    assert_eq!(find(&u.client, "roast_meat").await?.1, 0);
    u.auth.save_at_boundary(&dir)?;
    assert!(diet_on_disk(&dir, &blocks)?.1.starts_with("standard 20"));
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn refused_meals_change_nothing_and_stay_refused_under_the_same_operation() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_diet(&dir, &blocks, 0, "standard 20")?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    give(&u.client, 1, "berry", 2).await?;
    give(&u.client, 2, "cobble", 5).await?;

    // 饱腹已满、不是食物、空格：都被拒，背包不动，同号重试仍被拒并核账为未执行。
    for (op, item) in [(3, "berry"), (4, "cobble")] {
        assert!(eat(&u, op, item, Mode::Tcp).await.is_err(), "{item}");
        assert!(eat(&u, op, item, Mode::Quic).await.is_err(), "{item}");
    }
    let cmd = AuthorityCommand::Eat { slot: 30 };
    let sent = u.client.submit_command(Mode::Tcp, OpId(5), &cmd).await;
    assert!(sent.is_err(), "空格");
    let q = u.client.query_command(Mode::Tcp, OpId(5), &cmd).await?;
    assert_eq!(q, CommandOutcome::NotExecuted);
    assert_eq!(find(&u.client, "berry").await?.1, 2);
    assert_eq!(find(&u.client, "cobble").await?.1, 5);
    u.auth.save_at_boundary(&dir)?;
    let (rev, text) = diet_on_disk(&dir, &blocks).unwrap_or((0, "standard 20".into()));
    assert_eq!(rev, 0, "没有写过分片或修订不变");
    assert!(text.starts_with("standard 20"));
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn new_players_start_with_full_unified_hunger_and_legacy_relaxed_migrates() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    give(&u.client, 1, "berry", 1).await?;
    // 统一生存规则下新玩家饱腹 20（满），满饱腹不能吃。
    assert!(eat(&u, 2, "berry", Mode::Tcp).await.is_err());
    assert_eq!(find(&u.client, "berry").await?.1, 1);
    u.handle.abort();
    drop(u);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;

    // 旧版宽松档分片读取时自动迁移为满饱食生存状态。
    let dir2 = home.path().join("save2");
    make_save(&dir2)?;
    seed_diet(&dir2, &blocks, 0, "relaxed 0")?;
    let (u, _) = start_with(&dir2, &id, grants(false)?, |c| {
        c.diet_level = mw_mod_diet::Intensity::Relaxed
    })
    .await?;
    give(&u.client, 1, "berry", 1).await?;
    assert!(eat(&u, 2, "berry", Mode::Tcp).await.is_err());
    u.auth.save_at_boundary(&dir2)?;
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn the_diet_survives_a_restart_and_a_crash_replays_the_meal_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    seed_diet(&dir, &blocks, 4, "standard 10")?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    give(&u.client, 1, "berry", 3).await?;
    let first = eat(&u, 2, "berry", Mode::Tcp).await?;
    u.auth.save_at_boundary(&dir)?;
    for _ in 0..40 {
        u.auth.tick()?;
    }
    // 边界之后等 2000 ms（推进 2 格：5 → 7）再吃一份，修订 7 → 8，然后崩溃：这一份只在日志里。
    let second = eat(&u, 3, "berry", Mode::Tcp).await?;
    assert_eq!((first, second), (receipt(5), receipt(8)));
    crash(u).await;

    // 重放：饱腹 10+3+3 = 16，背包 3-2 = 1；原号得原回执，不再扣料。
    let u = up(&dir, &id).await?;
    assert_eq!(find(&u.client, "berry").await?.1, 1);
    assert_eq!(eat(&u, 3, "berry", Mode::Tcp).await?, second);
    assert_eq!(eat(&u, 2, "berry", Mode::Quic).await?, first);
    assert_eq!(find(&u.client, "berry").await?.1, 1);
    u.auth.save_at_boundary(&dir)?;
    let (rev, text) = diet_on_disk(&dir, &blocks)?;
    assert_eq!(rev, 8);
    assert!(text.starts_with("standard 16"), "{text}");
    crash(u).await;

    // 边界之后再崩溃：已含的记录不再重放，饮食不变；新的一餐从 16 接着加到 19。
    let u = up(&dir, &id).await?;
    assert_eq!(eat(&u, 4, "berry", Mode::Tcp).await?, receipt(9));
    u.auth.save_at_boundary(&dir)?;
    assert!(diet_on_disk(&dir, &blocks)?.1.starts_with("standard 19"));
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn corrupt_diet_shards_refuse_to_start_but_missing_ones_are_new_players() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    give(&u.client, 1, "berry", 1).await?;
    u.auth.save_at_boundary(&dir)?;
    u.handle.abort();
    drop(u);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    seed_diet(&dir, &blocks, 0, "standard 10")?;
    let mut store = mw_save::DirStore::open(&dir, &blocks)?;
    store.begin_batch();
    mw_save::StateStore::write_state(&mut store, "authority-diet-7", b"junk")?;
    mw_save::ChunkStore::flush(&mut store)?;
    drop(store);
    let err = mw_network::authority::AuthorityService::open(
        mw_network::authority::AuthorityConfig::new(&dir, grants(false)?),
    )
    .err()
    .expect("损坏的饮食分片拒绝开服");
    assert!(err.to_string().contains("饮食"), "{err}");
    Ok(())
}
