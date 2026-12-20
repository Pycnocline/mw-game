//! 容器内容查询（`MWB1`）：内容与修订随权威状态前进、双传输一致，鉴权同背包查询并限于授权区块。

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

#[allow(dead_code)]
mod support;
use support::chests::{held, items, make_save, seeded, CHEST, FAR, FOREIGN};
use support::POS;

const A: [u8; 32] = [41; 32];

async fn rig() -> Result<(tempfile::TempDir, LiveClient, LiveClient)> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, Some(&seeded()))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let trust = Trust::Pinned(id.fingerprint());
    let known = LiveClient::new(server.local_addr(), trust.clone(), A);
    let stranger = LiveClient::new(server.local_addr(), trust, [9; 32]);
    tokio::spawn(server.run());
    Ok((home, known, stranger))
}

/// 解码查询结果，返回修订与该坐标箱内某物品件数。
async fn look(c: &LiveClient, mode: Mode, pos: [i32; 3], item: &str) -> Result<(u64, Option<u32>)> {
    let (_, snap) = c.fetch_container(mode, pos).await?;
    let held_n = match snap.data {
        None => None,
        Some(bytes) => {
            let all = Containers::decode(&bytes, items()).map_err(|e| anyhow::anyhow!(e))?;
            assert_eq!(all.len(), 1, "回复只含查询的那一个容器");
            held(&all, pos, item)
        }
    };
    Ok((snap.revision, held_n))
}

#[tokio::test]
async fn query_tracks_authoritative_contents_and_revisions_over_both_transports() -> Result<()> {
    let (_home, a, _) = rig().await?;
    let (rev0, cobble) = look(&a, Mode::Tcp, CHEST, "cobble").await?;
    assert_eq!((rev0, cobble), (0, Some(8)), "预置容器未写过，修订为 0");
    assert_eq!(look(&a, Mode::Quic, CHEST, "sand").await?, (0, Some(4)));
    // 没有容器的坐标：有回复、无内容，授权区块内不算错误。
    assert_eq!(look(&a, Mode::Tcp, [4, 1, 0], "cobble").await?, (0, None));
    // 取出 5 个圆石后，查询到的修订与回执一致，内容随之变化。
    let take = |count, rev| AuthorityCommand::Container {
        pos: CHEST,
        kind: 0,
        slot: 0,
        count,
        expect_rev: rev,
    };
    let (_, receipt) = a.submit_command(Mode::Tcp, OpId(1), &take(5, rev0)).await?;
    let (rev1, cobble) = look(&a, Mode::Quic, CHEST, "cobble").await?;
    assert_eq!((rev1, cobble), (receipt.revision, Some(3)));
    assert!(rev1 > rev0);
    // 用查询到的修订核对：新修订通过，同一修订再用即为旧修订而被拒。
    a.submit_command(Mode::Tcp, OpId(2), &take(3, rev1)).await?;
    assert!(a
        .submit_command(Mode::Tcp, OpId(3), &take(1, rev1))
        .await
        .is_err());
    let (rev2, cobble) = look(&a, Mode::Tcp, CHEST, "cobble").await?;
    assert_eq!(cobble, Some(0));
    assert!(rev2 > rev1);
    // 把手里取出的圆石放回两个，后续查询能看到。
    let put = AuthorityCommand::Container {
        pos: CHEST,
        kind: 1,
        slot: 5,
        count: 2,
        expect_rev: rev2,
    };
    a.submit_command(Mode::Quic, OpId(5), &put).await?;
    assert_eq!(look(&a, Mode::Tcp, CHEST, "cobble").await?.1, Some(2));
    Ok(())
}

#[tokio::test]
async fn unknown_tickets_and_ungranted_chunks_cannot_read_containers() -> Result<()> {
    let (_home, a, stranger) = rig().await?;
    for mode in [Mode::Tcp, Mode::Quic] {
        assert!(stranger.fetch_container(mode, CHEST).await.is_err());
        // 无授权区块里的箱子真实存在，但已知票据也读不到，且与“没有箱子”同样被拒。
        assert!(a.fetch_container(mode, FOREIGN).await.is_err());
        assert!(a.fetch_container(mode, [-100, 1, 0]).await.is_err());
    }
    // 授权区块内的远处箱子不受触达距离限制：查询是只读的，写入仍由 Container 命令限制。
    assert_eq!(look(&a, Mode::Tcp, FAR, "cobble").await?.1, Some(2));
    Ok(())
}
