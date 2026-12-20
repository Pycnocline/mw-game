//! 权威容器：箱包互转守恒、抢拿只一人入账、拆带内容的箱子、越权与过期修订被拒且状态不变。

use anyhow::Result;
use mw_mod_containers::Containers;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use mw_world::Registry;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::chests::{held, make_save, seeded, stored, CHEST, FAR, FOREIGN, WALLED};
use support::{give, stored_count, POS};

const A: [u8; 32] = [41; 32];
const B: [u8; 32] = [42; 32];

struct Rig {
    _home: tempfile::TempDir,
    dir: std::path::PathBuf,
    blocks: Registry,
    auth: Arc<AuthorityService>,
    a: LiveClient,
    b: LiveClient,
}

async fn rig() -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, Some(&seeded()))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    for (ticket, player) in [(A, 7), (B, 8)] {
        grants.grant(hash_ticket(&ticket), PlayerId(player), 1, POS)?;
        grants.grant_commands(PlayerId(player), [CommandPerm::Give]);
    }
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let trust = Trust::Pinned(id.fingerprint());
    let (a, b) = (
        LiveClient::new(server.local_addr(), trust.clone(), A),
        LiveClient::new(server.local_addr(), trust, B),
    );
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks,
        auth,
        a,
        b,
    })
}

impl Rig {
    fn count(&self, player: u64, item: &str) -> Result<u32> {
        self.auth.save_at_boundary(&self.dir)?;
        Ok(stored_count(&self.dir, &self.blocks, player, item).unwrap_or(0))
    }

    fn chests(&self) -> Result<Containers> {
        self.auth.save_at_boundary(&self.dir)?;
        stored(&self.dir, &self.blocks)
    }
}

fn container(pos: [i32; 3], kind: u8, slot: u16, count: u32, rev: u64) -> AuthorityCommand {
    AuthorityCommand::Container {
        pos,
        kind,
        slot,
        count,
        expect_rev: rev,
    }
}

#[tokio::test]
async fn two_players_taking_the_same_stack_only_one_gets_it() -> Result<()> {
    let r = rig().await?;
    let take = container(CHEST, 0, 0, 8, 0);
    let (ra, rb) = tokio::join!(
        r.a.submit_command(Mode::Quic, OpId(1), &take),
        r.b.submit_command(Mode::Tcp, OpId(1), &take)
    );
    assert_eq!(ra.is_ok() as u8 + rb.is_ok() as u8, 1, "{ra:?} {rb:?}");
    let (winner, loser) = if ra.is_ok() { (7, 8) } else { (8, 7) };
    assert_eq!(r.count(winner, "base:cobble")?, 8);
    assert_eq!(r.count(loser, "base:cobble")?, 0);
    let all = r.chests()?;
    assert_eq!(held(&all, CHEST, "cobble"), Some(0));
    assert_eq!(held(&all, CHEST, "sand"), Some(4), "别的格不受影响");
    // 输家换号再拿仍被拒，也不会多出物品。
    let (client, op) = if winner == 7 { (&r.b, 2) } else { (&r.a, 2) };
    assert!(client
        .submit_command(Mode::Tcp, OpId(op), &take)
        .await
        .is_err());
    assert_eq!(
        r.count(7, "base:cobble")? + r.count(8, "base:cobble")?,
        8,
        "总量守恒"
    );
    Ok(())
}

#[tokio::test]
async fn transfers_conserve_items_and_old_revisions_are_refused() -> Result<()> {
    let r = rig().await?;
    give(&r.a, 1, "stone", 3).await?;
    let before = |item: &str| -> Result<u32> {
        Ok(held(&r.chests()?, CHEST, item).unwrap() + r.count(7, &format!("base:{item}"))?)
    };
    assert_eq!((before("cobble")?, before("stone")?), (8, 3));
    // 放入手持的 3 块石头到空格 5，回执带容器修订。
    let (_, put) =
        r.a.submit_command(Mode::Quic, OpId(2), &container(CHEST, 1, 5, 3, 0))
            .await?;
    assert_eq!(put.revision, 1);
    // 同号重放得到原回执，不再放入。
    let (_, again) =
        r.a.submit_command(Mode::Tcp, OpId(2), &container(CHEST, 1, 5, 3, 0))
            .await?;
    assert_eq!(again, put);
    // 取出 5 个圆石：要求与回执一致的修订。
    let (_, took) =
        r.a.submit_command(Mode::Tcp, OpId(4), &container(CHEST, 0, 0, 5, put.revision))
            .await?;
    assert_eq!(took.revision, put.revision + 1);
    // 带旧修订的请求：整条拒绝，状态不变。
    let stale = container(CHEST, 0, 0, 3, put.revision);
    assert!(r
        .a
        .submit_command(Mode::Tcp, OpId(3), &stale)
        .await
        .is_err());
    assert_eq!(held(&r.chests()?, CHEST, "cobble"), Some(3));
    assert_eq!(r.count(7, "base:cobble")?, 5);
    assert_eq!(r.count(7, "base:cobble")?, 5);
    assert_eq!(held(&r.chests()?, CHEST, "cobble"), Some(3));
    // 守恒：箱子加背包，期初加产出减消耗。
    assert_eq!(held(&r.chests()?, CHEST, "stone"), Some(3));
    assert_eq!(r.count(7, "base:stone")?, 0);
    assert_eq!(held(&r.chests()?, CHEST, "sand"), Some(4));
    assert_eq!(r.count(7, "base:cobble")? + 3, 8);
    Ok(())
}

#[tokio::test]
async fn out_of_reach_walled_and_foreign_chests_are_refused_without_changes() -> Result<()> {
    let r = rig().await?;
    give(&r.a, 1, "stone", 1).await?;
    let before = r.chests()?.encode().unwrap();
    for (i, pos) in [FAR, WALLED, FOREIGN].into_iter().enumerate() {
        let op = OpId(10 + i as u64);
        for cmd in [container(pos, 0, 0, 1, 0), container(pos, 1, 3, 1, 0)] {
            assert!(
                r.a.submit_command(Mode::Tcp, op, &cmd).await.is_err(),
                "{pos:?} {cmd:?}"
            );
        }
    }
    assert_eq!(r.chests()?.encode().unwrap(), before);
    assert_eq!(r.count(7, "base:cobble")?, 0);
    assert_eq!(r.count(7, "base:stone")?, 1);
    Ok(())
}

#[tokio::test]
async fn breaking_a_filled_chest_moves_contents_into_the_bag_exactly_once() -> Result<()> {
    let r = rig().await?;
    let dig = AuthorityCommand::Break {
        pos: CHEST,
        face: 2,
        expect_chunk_rev: 0,
    };
    let (_, first) = r.a.submit_command(Mode::Quic, OpId(1), &dig).await?;
    let (_, again) = r.a.submit_command(Mode::Tcp, OpId(1), &dig).await?;
    assert_eq!(again, first, "同号重放得到原回执");
    assert_eq!(r.count(7, "base:cobble")?, 8);
    assert_eq!(r.count(7, "base:sand")?, 4);
    let all = r.chests()?;
    assert!(all.get(CHEST).is_none(), "容器随方块移除");
    assert_eq!(held(&all, FAR, "cobble"), Some(2), "别的箱子不受影响");
    // 方块已没有：换号再挖被拒，不会再入账。
    assert!(r.a.submit_command(Mode::Tcp, OpId(2), &dig).await.is_err());
    assert_eq!(r.count(7, "base:cobble")?, 8);
    Ok(())
}

#[tokio::test]
async fn full_bag_refuses_the_whole_unbox() -> Result<()> {
    let r = rig().await?;
    // 塞满背包：36 格各放一整堆圆石。
    let mut filled = false;
    for i in 0..40u64 {
        if give(&r.a, 100 + i, "stone", 64).await.is_err() {
            filled = true;
            break;
        }
    }
    assert!(filled, "背包应当被塞满");
    let dig = AuthorityCommand::Break {
        pos: CHEST,
        face: 2,
        expect_chunk_rev: 0,
    };
    assert!(r.a.submit_command(Mode::Tcp, OpId(1), &dig).await.is_err());
    assert_eq!(
        held(&r.chests()?, CHEST, "cobble"),
        Some(8),
        "放不下整条拒绝"
    );
    assert_eq!(held(&r.chests()?, CHEST, "sand"), Some(4));
    Ok(())
}
