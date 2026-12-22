//! 账号密码进服：两种传输注册与登录，出生区块没存盘时现生成，重启和换设备后背包与位置仍在。
use anyhow::Result;
use mw_network::{
    authority::{
        accounts_api::{AuthError, FileAccounts, Kind, Policy, Request, FIRST_PLAYER},
        AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient, PlayerMove,
    },
    identity::Identity,
    observe_fingerprint,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_world::{BlockRegistry, ChunkPos, Registry};
use mw_worldgen::{Palette, WorldGen};
use std::{collections::BTreeSet, net::SocketAddr, num::NonZeroU32, path::Path, sync::Arc};

fn world(dir: &Path) -> Result<BTreeSet<ChunkPos>> {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let generator = WorldGen::standard(123, palette);
    // 出生地面取生成地形里这一列最高的实心块。
    let height = (-64..192)
        .rev()
        .find(|&y| {
            let at = mw_world::BlockPos::new(0, y, 0);
            let id = generator.chunk(at.chunk()).get(at.local());
            reg.is_solid(id) && !reg.is_liquid(id)
        })
        .unwrap();
    let meta = WorldMeta {
        seed: 123,
        spawn: Some([0, i64::from(height), 0]),
        ..Default::default()
    };
    DirStore::create_generational(dir, &reg, meta)?.flush()?;
    let y = mw_world::BlockPos::new(0, height, 0).chunk().y;
    let top = mw_world::BlockPos::new(0, height + 2, 0).chunk().y;
    Ok([y, top].map(|y| ChunkPos::new(0, y, 0)).into())
}

struct Running {
    auth: Arc<AuthorityService>,
    addr: SocketAddr,
    pin: String,
    task: tokio::task::JoinHandle<Result<()>>,
}

async fn start(save: &Path, home: &Path, spawn: BTreeSet<ChunkPos>) -> Result<Running> {
    let policy = Policy {
        iterations: NonZeroU32::new(1000).unwrap(),
        ..Policy::default()
    };
    let accounts = FileAccounts::open(home.join("accounts"), policy)?;
    let mut grants = AuthorityGrants::new();
    grants.open_to(Arc::new(accounts), spawn, ["Boss".to_owned()])?;
    let auth = AuthorityService::open(AuthorityConfig::new(save, grants))?;
    let id = Identity::load_or_create(&home.join("id"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    Ok(Running {
        addr: server.local_addr(),
        pin: id.fingerprint(),
        auth,
        task: tokio::spawn(server.run()),
    })
}

impl Running {
    fn client(&self, token: [u8; 32]) -> LiveClient {
        LiveClient::new(self.addr, Trust::Pinned(self.pin.clone()), token)
    }
}

fn ask<'a>(kind: Kind, name: &'a str, password: &'a str) -> Request<'a> {
    Request {
        kind,
        name,
        password,
        invite: "",
    }
}

/// 首次开服自动建的世界，按开服时的装配打开后能注册、落地、发物品。
#[tokio::test]
async fn a_freshly_created_world_can_be_joined() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let save = tmp.path().join("world");
    let [x, y, z] = mw_network::authority::create_world(&save, 7)?;
    let floor = mw_world::BlockPos::new(x.try_into()?, y.try_into()?, z.try_into()?);
    let spawn: BTreeSet<_> = [-1, 0, 2].map(|dy| floor.offset([0, dy, 0]).chunk()).into();
    let accounts = FileAccounts::open(tmp.path().join("accounts"), Policy::default())?;
    let mut grants = AuthorityGrants::new();
    grants.open_to(Arc::new(accounts), spawn, ["boss".to_owned()])?;
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&save, grants))?;
    let id = Identity::load_or_create(&tmp.path().join("id"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let (addr, pin) = (server.local_addr(), id.fingerprint());
    let task = tokio::spawn(server.run());
    let anonymous = LiveClient::new(addr, Trust::Pinned(pin.clone()), [1; 32]);
    assert_eq!(anonymous.server_build(Mode::Tcp).await?, "");
    let boss = anonymous
        .authenticate(Mode::Quic, &ask(Kind::Register, "boss", "secret-1"))
        .await??;
    let client = LiveClient::new(addr, Trust::Pinned(pin), boss.token);
    let feet = client.fetch_spawn(Mode::Quic).await?.feet;
    // 落在选好的出生点上，不是别处的备用地面。
    assert_eq!(feet.map(|v| v.floor() as i64), [x, y, z]);
    client
        .update_presence(Mode::Quic, PlayerMove::default())
        .await?;
    client
        .submit_server_command(Mode::Tcp, OpId(1), "/give stone 5")
        .await?;
    task.abort();
    Ok(())
}

#[tokio::test]
async fn accounts_keep_their_position_and_inventory() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let (save, home) = (tmp.path().join("world"), tmp.path().join("server"));
    std::fs::create_dir_all(&home)?;
    let spawn = world(&save)?;
    let first = start(&save, &home, spawn.clone()).await?;
    assert_eq!(
        observe_fingerprint(first.addr, Mode::Quic).await?,
        first.pin
    );
    assert_eq!(observe_fingerprint(first.addr, Mode::Tcp).await?, first.pin);

    let anonymous = first.client([1; 32]);
    assert!(anonymous.fetch_spawn(Mode::Tcp).await.is_err());
    let boss = anonymous
        .authenticate(Mode::Quic, &ask(Kind::Register, "boss", "secret-1"))
        .await??;
    assert_eq!(boss.player, FIRST_PLAYER);
    let guest = anonymous
        .authenticate(Mode::Tcp, &ask(Kind::Register, "林间", "secret-2"))
        .await??;
    for (kind, password, expected) in [
        (Kind::Register, "secret-9", AuthError::NameTaken),
        (Kind::Login, "wrong-pass", AuthError::Credentials),
    ] {
        let reply = anonymous
            .authenticate(Mode::Tcp, &ask(kind, "林间", password))
            .await?;
        assert_eq!(reply.map(|s| s.player), Err(expected));
    }

    let client = first.client(boss.token);
    let home_feet = client.fetch_spawn(Mode::Quic).await?.feet;
    // 报过一次位姿后，服务端才有视距中心，出生区块之外的地形随之开放。
    let (_, joined) = client
        .update_presence(Mode::Quic, PlayerMove::default())
        .await?;
    let report = PlayerMove {
        lease: joined.lease,
        sequence: 1,
        pose: Some(joined.pose),
    };
    client.update_presence(Mode::Quic, report).await?;
    client
        .submit_server_command(Mode::Tcp, OpId(1), "/give stone 5")
        .await?;
    // 走出出生区块：开放规则覆盖整个世界。
    let far = [home_feet[0] + 100., home_feet[1] + 40., home_feet[2]];
    for dy in [0., 1.] {
        let [x, y, z] = [far[0], far[1] + dy, far[2]].map(|v| v.floor() as i32);
        let chunk = mw_world::BlockPos::new(x, y, z).chunk();
        client.prepare_chunk(Mode::Quic, chunk).await?;
    }
    let line = format!("/tp {} {} {}", far[0], far[1], far[2]);
    client
        .submit_server_command(Mode::Tcp, OpId(2), &line)
        .await?;
    let before = client.fetch_inventory(Mode::Tcp).await?;
    let other = first.client(guest.token);
    // 没被点名的账号没有管理命令。
    assert!(other
        .submit_server_command(Mode::Tcp, OpId(1), "/give stone 5")
        .await
        .is_err());
    first.auth.save_at_boundary(&save)?;
    first.task.abort();
    let _ = first.task.await;
    drop(first.auth);

    let second = start(&save, &home, spawn).await?;
    // 记住的凭证重启后仍可用；另一台设备用密码登录得到同一个玩家。
    let again = second.client(boss.token);
    assert_eq!(again.fetch_spawn(Mode::Tcp).await?.feet, far);
    let new_device = second
        .client([1; 32])
        .authenticate(Mode::Quic, &ask(Kind::Login, "BOSS", "secret-1"))
        .await??;
    assert_eq!(new_device.player, boss.player);
    let elsewhere = second.client(new_device.token);
    assert_eq!(elsewhere.fetch_spawn(Mode::Quic).await?.feet, far);
    let after = elsewhere.fetch_inventory(Mode::Quic).await?;
    assert_eq!(
        format!("{:?}", after.1.data),
        format!("{:?}", before.1.data)
    );
    second.task.abort();
    Ok(())
}
