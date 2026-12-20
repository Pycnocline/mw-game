//! 容器的存档与交接日志：保存后重开仍在、日志已写而世界未存档时重放一致、损坏的容器域拒绝开服。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{DirStore, StateStore};
use mw_session::{OpId, PlayerId};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::chests::{held, make_save, seeded, stored, CHEST, FAR};
use support::{give, stored_count, POS};

const A: [u8; 32] = [41; 32];

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

fn open(dir: &Path) -> Result<Arc<AuthorityService>> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    AuthorityService::open(AuthorityConfig::new(dir, grants))
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let auth = open(dir)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), A);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        client,
        handle,
    })
}

/// 模拟崩溃：不做边界存档，直接丢掉服务，等模拟线程退出释放日志。
async fn crash(up: Up) {
    up.handle.abort();
    drop(up.client);
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

fn container(pos: [i32; 3], kind: u8, slot: u16, count: u32) -> AuthorityCommand {
    AuthorityCommand::Container {
        pos,
        kind,
        slot,
        count,
        expect_rev: 0,
    }
}

fn select(slot: u16) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

#[tokio::test]
async fn chests_survive_a_save_and_a_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, Some(&seeded()))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    up.client
        .submit_command(Mode::Tcp, OpId(1), &container(CHEST, 0, 0, 5))
        .await?;
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(held(&stored(&dir, &blocks)?, CHEST, "cobble"), Some(3));
    crash(up).await;

    let up = start(&dir, &id).await?;
    // 重开后箱子里还剩 3 个圆石：再取 3 个成功，取 4 个被拒。
    let c = &up.client;
    assert!(c
        .submit_command(Mode::Tcp, OpId(2), &container(CHEST, 0, 0, 4))
        .await
        .is_err());
    c.submit_command(Mode::Tcp, OpId(3), &container(CHEST, 0, 0, 3))
        .await?;
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(held(&stored(&dir, &blocks)?, CHEST, "cobble"), Some(0));
    assert_eq!(stored_count(&dir, &blocks, 7, "base:cobble")?, 8);
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn crash_after_journal_before_boundary_replays_chests_and_bag_without_double_credit(
) -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, Some(&seeded()))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    let c = &up.client;
    give(c, 1, "chest", 1).await?;
    give(c, 2, "stone", 2).await?;
    // 放下箱子（同一次提交里创建空容器），再选中石头放进去。
    let wall = AuthorityCommand::Use {
        pos: [1, 1, 2],
        face: 5,
        hand: 0,
        look: mw_network::authority::LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let (_, placed) = c.submit_command(Mode::Tcp, OpId(1), &wall).await?;
    let (_, sel) = c.submit_command(Mode::Tcp, OpId(2), &select(1)).await?;
    let (_, stowed) = c
        .submit_command(Mode::Quic, OpId(3), &container([1, 1, 1], 1, 4, 2))
        .await?;
    // 取出箱子里的圆石，再拆另一个带内容的箱子（交接，写完落盘）。
    let (_, took) = c
        .submit_command(Mode::Tcp, OpId(4), &container(CHEST, 0, 0, 8))
        .await?;
    let dig = AuthorityCommand::Break {
        pos: CHEST,
        face: 2,
        expect_chunk_rev: 0,
    };
    let (_, dug) = c.submit_command(Mode::Quic, OpId(5), &dig).await?;
    // 超距被拒，封存为未执行。
    let far = container(FAR, 0, 0, 1);
    assert!(c.submit_command(Mode::Tcp, OpId(6), &far).await.is_err());
    crash(up).await;

    let up = start(&dir, &id).await?;
    let c = &up.client;
    // 原号重试得到同一回执，不再执行。
    for (op, cmd, want) in [
        (1, &wall, placed),
        (2, &select(1), sel),
        (3, &container([1, 1, 1], 1, 4, 2), stowed),
        (4, &container(CHEST, 0, 0, 8), took),
        (5, &dig, dug),
    ] {
        let (_, got) = c.submit_command(Mode::Tcp, OpId(op), cmd).await?;
        assert_eq!(got, want, "op {op}");
    }
    assert!(c.submit_command(Mode::Tcp, OpId(6), &far).await.is_err());
    up.auth.save_at_boundary(&dir)?;
    let all = stored(&dir, &blocks)?;
    assert_eq!(
        held(&all, [1, 1, 1], "stone"),
        Some(2),
        "新箱子里是放进去的石头"
    );
    assert!(all.get(CHEST).is_none(), "拆掉的箱子已移除");
    assert_eq!(held(&all, FAR, "cobble"), Some(2));
    // 背包：先取出的 8 个圆石，拆箱得到剩下的 4 个沙；放进新箱子的石头不在背包里。
    assert_eq!(stored_count(&dir, &blocks, 7, "base:cobble")?, 8);
    assert_eq!(stored_count(&dir, &blocks, 7, "base:sand")?, 4);
    assert_eq!(stored_count(&dir, &blocks, 7, "base:stone")?, 0);
    crash(up).await;

    // 边界之后再崩溃：已含的记录不再重放，箱子与背包不变。
    let up = start(&dir, &id).await?;
    up.auth.save_at_boundary(&dir)?;
    let all = stored(&dir, &blocks)?;
    assert_eq!(held(&all, [1, 1, 1], "stone"), Some(2));
    assert_eq!(stored_count(&dir, &blocks, 7, "base:cobble")?, 8);
    up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_corrupt_chests_domain_refuses_to_start_but_a_missing_one_is_empty() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, None)?;
    // 旧存档没有容器域：开服成功，箱子都不存在。
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = start(&dir, &id).await?;
    assert!(up
        .client
        .submit_command(Mode::Tcp, OpId(1), &container(CHEST, 0, 0, 1))
        .await
        .is_err());
    up.handle.abort();
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    // 域存在但无法解码：拒绝开服并指明是哪个域。
    let mut store = DirStore::open(&dir, &blocks)?;
    store.begin_batch();
    store.write_state("chests", b"\x03garbage")?;
    mw_save::ChunkStore::flush(&mut store)?;
    drop(store);
    let err = open(&dir)
        .err()
        .expect("corrupt chests must refuse")
        .to_string();
    assert!(err.contains("chests"), "{err}");
    Ok(())
}
