//! 服务端死亡链路：`/kill` 经体征域判死，遗物箱同一次提交放下，同一序号只办一次，
//! 回执重放、重启与崩溃重放都一致，背包与箱子守恒。期望值按规则手推，不取自实现。

use anyhow::Result;
use mw_network::{
    authority::{hash_ticket, AuthorityGrants, CommandPerm, LiveClient},
    identity::Identity,
    Mode,
};
use mw_session::{OpId, PlayerId};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::chests::{held as boxed, make_save, stored};
use support::death::{crash, held, start, state, Up};
use support::{give, POS};

const A: [u8; 32] = [41; 32];

fn grants() -> Result<AuthorityGrants> {
    let mut g = AuthorityGrants::new();
    g.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    g.grant_commands(PlayerId(7), [CommandPerm::Give]);
    Ok(g)
}

async fn up(dir: &Path, id: &Identity) -> Result<Up> {
    start(dir, id, grants()?, A).await
}

/// 身上放 70 个圆石（一满堆加 6 个）与 3 块石头，共 73 件。
async fn load_up(c: &LiveClient) -> Result<()> {
    give(c, 1, "cobble", 70).await?;
    give(c, 2, "stone", 3).await
}

async fn kill(
    c: &LiveClient,
    op: u64,
    mode: Mode,
) -> Result<mw_network::authority::ServerCommandReceipt> {
    Ok(c.submit_server_command(mode, OpId(op), "/kill").await?.1)
}

#[tokio::test]
async fn kill_places_one_relic_chest_with_everything_and_is_done_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = up(&dir, &id).await?;
    let c = &up.client;
    load_up(c).await?;
    assert_eq!((held(c, "cobble").await?, held(c, "stone").await?), (70, 3));

    let first = kill(c, 3, Mode::Tcp).await?;
    // 出生在 (0,1,0) 的石块上；脚下 3×3×3 邻域按固定顺序，x=-1、z=-1 的格在未加载区块里，
    // 第一个可用的是 i=5 即 (+1, 0, 0) → (1,1,0)。
    assert_eq!(first.message, "killed, death 1 relic 1 1 0 moved 73");
    assert_eq!(first.chunk, Some(mw_world::ChunkPos::new(0, 0, 0)));
    // 背包清空，箱子里是全部物品（守恒：70+3 = 73）。
    assert_eq!((held(c, "cobble").await?, held(c, "stone").await?), (0, 0));
    up.auth.save_at_boundary(&dir)?;
    let all = stored(&dir, &blocks)?;
    assert_eq!(boxed(&all, [1, 1, 0], "cobble"), Some(70));
    assert_eq!(boxed(&all, [1, 1, 0], "stone"), Some(3));

    // 同一操作号重试得到原回执，不再执行；新操作号再杀已死亡的玩家被拒，状态都不变。
    assert_eq!(kill(c, 3, Mode::Quic).await?, first);
    assert!(kill(c, 4, Mode::Tcp).await.is_err());
    up.auth.save_at_boundary(&dir)?;
    let again = stored(&dir, &blocks)?;
    assert_eq!(boxed(&again, [1, 1, 0], "cobble"), Some(70));
    assert_eq!(again.get([1, 1, 1]).map(|_| ()), None, "没有第二个箱子");
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn an_empty_inventory_dies_without_a_chest_and_the_notice_says_so() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = up(&dir, &id).await?;
    let c = &up.client;
    assert_eq!(
        c.fetch_death(Mode::Tcp, 0).await?.1.seq,
        0,
        "没死过没有通知"
    );
    let r = kill(c, 1, Mode::Tcp).await?;
    assert_eq!(r.message, "killed, death 1 relic none moved 0");
    assert_eq!(r.chunk, None);
    let n = c.fetch_death(Mode::Quic, 0).await?.1;
    assert_eq!((n.seq, n.relic, n.moved), (1, None, 0));
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn the_death_notice_is_polled_by_sequence_and_survives_a_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    load_up(&u.client).await?;
    kill(&u.client, 3, Mode::Tcp).await?;
    let n = u.client.fetch_death(Mode::Tcp, 0).await?.1;
    assert_eq!((n.seq, n.relic, n.moved), (1, Some([1, 1, 0]), 73));
    assert_eq!(
        u.client.fetch_death(Mode::Quic, 1).await?.1.seq,
        0,
        "已见过的不再回"
    );
    u.auth.save_at_boundary(&dir)?;
    assert!(
        state(&dir, &blocks, "authority-vitals-7")?.is_some(),
        "按玩家分片落盘"
    );
    assert!(state(&dir, &blocks, "authority-vitals-index")?.is_some());
    crash(u).await;

    // 重启后体征保留：通知还在，玩家仍是死亡状态（再 /kill 被拒），箱子与背包不变。
    let u = up(&dir, &id).await?;
    assert_eq!(u.client.fetch_death(Mode::Tcp, 0).await?.1, n);
    assert!(kill(&u.client, 5, Mode::Tcp).await.is_err());
    assert_eq!(held(&u.client, "cobble").await?, 0);
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn crash_before_the_boundary_replays_the_death_without_double_effects() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    load_up(&u.client).await?;
    let first = kill(&u.client, 3, Mode::Tcp).await?;
    let notice = u.client.fetch_death(Mode::Tcp, 0).await?.1;
    crash(u).await;

    // 世界还没存档，日志里的死亡被重放：箱子、背包、体征与通知都回来，原号得到原回执。
    let u = up(&dir, &id).await?;
    let c = &u.client;
    assert_eq!(kill(c, 3, Mode::Tcp).await?, first);
    assert_eq!(c.fetch_death(Mode::Quic, 0).await?.1, notice);
    assert_eq!((held(c, "cobble").await?, held(c, "stone").await?), (0, 0));
    assert!(kill(c, 4, Mode::Tcp).await.is_err(), "重放后仍是死亡状态");
    u.auth.save_at_boundary(&dir)?;
    let all = stored(&dir, &blocks)?;
    assert_eq!(boxed(&all, [1, 1, 0], "cobble"), Some(70));
    assert_eq!(boxed(&all, [1, 1, 0], "stone"), Some(3));
    crash(u).await;

    // 边界之后再崩溃：已含的记录不再重放，结果不变，也没有第二个箱子。
    let u = up(&dir, &id).await?;
    assert_eq!(kill(&u.client, 3, Mode::Tcp).await?, first);
    u.auth.save_at_boundary(&dir)?;
    let all = stored(&dir, &blocks)?;
    assert_eq!(boxed(&all, [1, 1, 0], "cobble"), Some(70));
    assert!(all.get([1, 1, 1]).is_none());
    u.handle.abort();
    Ok(())
}

#[tokio::test]
async fn corrupt_vitals_refuse_to_start_but_missing_ones_are_new_players() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    // 没有体征域的旧存档：开服成功，玩家活着（/kill 可用）。
    let u = up(&dir, &id).await?;
    assert!(kill(&u.client, 1, Mode::Tcp).await.is_ok());
    u.auth.save_at_boundary(&dir)?;
    u.handle.abort();
    drop(u);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    // 把玩家的分片写坏：拒绝开服，不当作新玩家。
    let mut store = mw_save::DirStore::open(&dir, &blocks)?;
    store.begin_batch();
    mw_save::StateStore::write_state(&mut store, "authority-vitals-7", b"junk")?;
    mw_save::ChunkStore::flush(&mut store)?;
    drop(store);
    let err = mw_network::authority::AuthorityService::open(
        mw_network::authority::AuthorityConfig::new(&dir, grants()?),
    )
    .err()
    .expect("损坏的体征分片拒绝开服");
    assert!(err.to_string().contains("体征"), "{err}");
    Ok(())
}
