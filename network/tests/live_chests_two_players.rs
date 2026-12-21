//! 两名玩家同时从一个箱子取货时服务器中断：重启后库存与回执一致（#1781 场景 5）。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::chests::{held, make_save, seeded, stored, CHEST};
use support::{stored_count, POS};

const TICKETS: [[u8; 32]; 2] = [[41; 32], [42; 32]];
const PLAYERS: [u64; 2] = [7, 8];

struct Up {
    auth: Arc<AuthorityService>,
    clients: [LiveClient; 2],
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    for (ticket, player) in TICKETS.iter().zip(PLAYERS) {
        grants.grant(hash_ticket(ticket), PlayerId(player), 1, POS)?;
    }
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let client = |ticket| {
        let trust = Trust::Pinned(id.fingerprint());
        LiveClient::new(server.local_addr(), trust, ticket)
    };
    let clients = TICKETS.map(client);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    Ok(Up {
        auth,
        clients,
        handle,
    })
}

async fn crash(up: Up) {
    up.handle.abort();
    drop(up.clients);
    drop(up.auth);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

/// 从箱子第 0 格（8 个圆石）取 `count` 个。
fn take(count: u32) -> AuthorityCommand {
    AuthorityCommand::Container {
        pos: CHEST,
        kind: 0,
        slot: 0,
        count,
        expect_rev: 0,
    }
}

#[tokio::test]
async fn two_takers_interrupted_keep_bags_chest_and_receipts_consistent() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, Some(&seeded()))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    let [a, b] = &up.clients;
    let (one, two) = (take(3), take(4));
    let (first, second) = tokio::join!(
        a.submit_command(Mode::Tcp, OpId(1), &one),
        b.submit_command(Mode::Quic, OpId(1), &two),
    );
    let receipts = [first?.1, second?.1];
    crash(up).await;

    // 重启两次，每次都用原号重发：回执不变，货不多不少。
    let mut bags = None;
    for _ in 0..2 {
        let up = start(&dir, &id).await?;
        let [a, b] = &up.clients;
        assert_eq!(
            a.submit_command(Mode::Tcp, OpId(1), &one).await?.1,
            receipts[0]
        );
        assert_eq!(
            b.submit_command(Mode::Tcp, OpId(1), &two).await?.1,
            receipts[1]
        );
        up.auth.save_at_boundary(&dir)?;
        let now = [
            stored_count(&dir, &blocks, PLAYERS[0], "base:cobble")?,
            stored_count(&dir, &blocks, PLAYERS[1], "base:cobble")?,
        ];
        let left = held(&stored(&dir, &blocks)?, CHEST, "cobble").unwrap_or(0);
        assert_eq!(now[0] + now[1] + left, 8, "{now:?} 剩 {left}");
        assert_eq!(now, [3, 4]);
        assert_eq!(left, 1);
        assert_eq!(*bags.get_or_insert(now), now);
        crash(up).await;
    }
    Ok(())
}
