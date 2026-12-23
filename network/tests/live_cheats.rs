//! 创造与回家指令在服务端生效，以及谁能用。

use anyhow::Result;
use mw_network::{
    authority::{
        accounts_api::{FileAccounts, Kind, Policy, Request, FIRST_PLAYER},
        create_world, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, LiveClient,
        PlayerMove,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_session::{OpId, PlayerId};
use mw_world::BlockPos;
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use tokio::task::JoinHandle;

struct Player {
    client: LiveClient,
    op: AtomicU64,
}

impl Player {
    async fn run(&self, line: &str) -> Result<String> {
        let op = OpId(self.op.fetch_add(1, Ordering::Relaxed));
        let (_, receipt) = self
            .client
            .submit_server_command(Mode::Tcp, op, line)
            .await?;
        Ok(receipt.message)
    }

    async fn ok(&self, line: &str) -> String {
        self.run(line)
            .await
            .unwrap_or_else(|e| panic!("{line}: {e:#}"))
    }

    async fn denied(&self, line: &str) {
        assert!(self.run(line).await.is_err(), "{line} must be refused");
    }

    async fn join(&self) -> Result<[f32; 3]> {
        let (_, spawn) = self
            .client
            .update_presence(Mode::Tcp, PlayerMove::default())
            .await?;
        let first = PlayerMove {
            lease: spawn.lease,
            sequence: 1,
            pose: Some(spawn.pose),
        };
        self.client.update_presence(Mode::Tcp, first).await?;
        Ok(spawn.pose.feet)
    }

    async fn creative(&self) -> Result<bool> {
        Ok(self.client.fetch_inventory(Mode::Tcp).await?.1.creative)
    }
}

const PRIVILEGED: [&str; 10] = [
    "/gamemode creative",
    "/fly on",
    "/speed 2",
    "/gravity 32",
    "/tntspeed 40",
    "/clear",
    "/heal",
    "/spawnpoint",
    "/give base:stone 1",
    "/time set noon",
];

/// 开一台账号制的服务器，注册两个普通账号，返回它们和授权表。
async fn open(
    home: &std::path::Path,
    creative_guest: bool,
) -> Result<(
    Player,
    Player,
    [PlayerId; 2],
    AuthorityGrants,
    JoinHandle<Result<()>>,
)> {
    let save = home.join("save");
    let [x, y, z] = create_world(&save, 7)?;
    let floor = BlockPos::new(x.try_into()?, y.try_into()?, z.try_into()?);
    // 出生点和它北边都开服就载入，/vehicle 要在北边搭东西。
    let spawn: BTreeSet<_> = [-16, 0, 16]
        .into_iter()
        .flat_map(|dx| [-32, -16, 0].map(move |dz| (dx, dz)))
        .flat_map(|(dx, dz)| [-1, 0, 2, 16].map(move |dy| floor.offset([dx, dy, dz]).chunk()))
        .collect();
    let accounts = FileAccounts::open(home.join("accounts"), Policy::default())?;
    let mut grants = AuthorityGrants::new();
    grants.open_to(Arc::new(accounts), spawn, [])?;
    // 账号按注册顺序编号，第二个注册的是来客。
    if creative_guest {
        grants.grant_command(PlayerId(FIRST_PLAYER + 1), CommandPerm::Creative);
    }
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&save, grants.clone()))?;
    let id = Identity::load_or_create(&home.join("id"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let (addr, pin) = (server.local_addr(), id.fingerprint());
    let task = tokio::spawn(server.run());
    let anonymous = LiveClient::new(addr, Trust::Pinned(pin.clone()), [1; 32]);
    let mut made = Vec::new();
    for name in ["host", "guest"] {
        let request = Request {
            kind: Kind::Register,
            name,
            password: "secret-1",
            invite: "",
        };
        let session = anonymous.authenticate(Mode::Tcp, &request).await??;
        let client = LiveClient::new(addr, Trust::Pinned(pin.clone()), session.token);
        made.push((
            Player {
                client,
                op: 1.into(),
            },
            PlayerId(session.player),
        ));
    }
    let (guest, second) = made.pop().expect("guest");
    let (host, first) = made.pop().expect("host");
    Ok((host, guest, [first, second], grants, task))
}

#[tokio::test]
async fn creative_commands_follow_the_world_switch_and_permissions() -> Result<()> {
    let home = tempfile::tempdir()?;
    let (host, guest, [owner, _], grants, handle) = open(home.path(), false).await?;
    grants.set_host(owner, false);
    let start = host.join().await?;
    guest.join().await?;

    // 没开作弊的世界里，房主和普通玩家都用不了。
    for line in PRIVILEGED {
        host.denied(line).await;
        guest.denied(line).await;
    }
    // 回家、种子和饮食人人可用。
    assert!(guest.ok("/seed").await.starts_with("/seed 7 "));
    assert!(guest.ok("/diet").await.starts_with("/diet "));
    guest.denied("/cheats on").await;

    assert_eq!(host.ok("/cheats").await, "/cheats on");
    assert_eq!(grants.host(), Some((owner, true)));
    for line in PRIVILEGED {
        host.ok(line).await;
    }
    guest.denied("/gamemode creative").await;
    assert!(host.creative().await?);
    assert!(!guest.creative().await?);

    // 清背包。
    host.ok("/gamemode survival").await;
    host.ok("/give base:stone 5").await;
    let full = host.client.fetch_inventory(Mode::Tcp).await?.1;
    host.ok("/clear").await;
    let empty = host.client.fetch_inventory(Mode::Tcp).await?.1;
    assert!(empty.revision > full.revision);
    // 满血时回血是零点。
    assert_eq!(host.ok("/heal").await, "/heal 0");

    // 家、路标和出生点。
    assert_eq!(host.ok("/sethome").await, "/sethome");
    assert_eq!(host.ok("/home").await, "/home");
    host.ok("/waypoint add camp").await;
    host.ok("/tp camp").await;
    host.denied("/tp nowhere").await;
    assert_eq!(host.ok("/spawn").await, "/spawn");
    assert!(start.iter().all(|v| v.is_finite()));

    // 房主在创造模式里关掉作弊仍能用，回到生存就不行了。
    host.ok("/gamemode creative").await;
    host.ok("/cheats off").await;
    host.ok("/gamemode survival").await;
    host.denied("/fly on").await;
    host.denied("/bogus").await;

    handle.abort();
    Ok(())
}

#[tokio::test]
async fn the_creative_grant_covers_remote_players_without_a_host() -> Result<()> {
    let home = tempfile::tempdir()?;
    let (_, guest, _, _, handle) = open(home.path(), true).await?;
    guest.ok("/gamemode creative").await;
    assert!(guest.creative().await?);
    guest.denied("/cheats on").await;
    guest.denied("/give base:stone 1").await;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn the_ready_made_ring_and_vehicle_are_placed_by_the_server() -> Result<()> {
    let home = tempfile::tempdir()?;
    let (host, guest, [owner, _], grants, handle) = open(home.path(), false).await?;
    grants.set_host(owner, true);
    host.join().await?;
    guest.join().await?;
    for line in ["/ring", "/ring clear", "/vehicle car"] {
        guest.denied(line).await;
    }
    host.denied("/vehicle rocket").await;

    assert_eq!(host.ok("/ring").await, "/ring");
    // 调试构建里铺环要几秒，位置租约可能已经过期，重新报一次到。
    host.join().await?;
    let list = host.client.fetch_decks(Mode::Tcp).await?;
    assert_eq!(list.rings.len(), 1);
    // 整份方块能在单条回复的上限内发下去。
    let ring = host
        .client
        .fetch_deck_blocks(Mode::Tcp, list.rings[0].key, 0)
        .await?;
    assert!(ring.revision <= list.rings[0].revision);

    assert_eq!(host.ok("/ring clear").await, "/ring cleared 1");
    assert!(host.client.fetch_decks(Mode::Tcp).await?.rings.is_empty());

    assert_eq!(host.ok("/vehicle car").await, "/vehicle car");
    handle.abort();
    Ok(())
}
