//! 实时权威服务端最小闭环：加密握手、区块与掉落物同步、幂等放置命令、增量刷新与边界重启恢复。

use anyhow::{ensure, Result};
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient,
    },
    identity::Identity,
    snapshot::Transfer,
    trust::Trust,
    Mode, Server, Transport,
};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::fmt::Write;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_mw-network");
const TICKET: [u8; 32] = [73; 32];
const POS: ChunkPos = ChunkPos::new(0, 0, 0);

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn create_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        records: [(
            "items.names".into(),
            "base:copper,base:iron,base:wood".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(2));
    store.put(POS, &chunk);
    store.flush()?;

    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 2000 3000 0 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    Ok(blocks)
}

fn make_grants() -> Result<AuthorityGrants> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 3, POS)?;
    Ok(grants)
}

#[tokio::test]
async fn live_authority_roundtrip_idempotent_op_and_boundary_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    let blocks = create_save(&save_dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let trust = Trust::Pinned(id.fingerprint());

    let auth = AuthorityService::open(AuthorityConfig::new(&save_dir, make_grants()?))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());

    // 客户端使用不同物品注册顺序连接，仍应解析出同一稳定物品 base:iron。
    let cli_items = vec![
        "base:wood".to_owned(),
        "base:stone".to_owned(),
        "base:iron".to_owned(),
        "base:copper".to_owned(),
    ];
    let client = LiveClient::new(addr, trust.clone(), TICKET);
    let (path, how, v1) = client
        .fetch_scene(Mode::Quic, OpId(1), POS, None, &blocks, Some(&cli_items))
        .await?;
    assert_eq!((path, how), (Transport::Quic, Transfer::Full));
    let drop_ent = v1.scene().entities.values().next().unwrap();
    assert_eq!(v1.drop_item_name(drop_ent), Some("base:iron"));
    assert_eq!(&drop_ent.data[..4], &2u32.to_le_bytes());

    // 提交放置方块命令。
    let place = AuthorityCommand::PlaceBlock {
        pos: [2, 3, 4],
        block: "base:stone".into(),
    };
    let (_, r1) = client.submit_command(Mode::Quic, OpId(10), &place).await?;
    assert_eq!(r1.chunk, POS);
    assert_eq!(r1.placements, 1);

    // 跨传输重复提交同一 OpId：返回相同回执，服务端只生效一次。
    let (path2, r1_dup) = client.submit_command(Mode::Tcp, OpId(10), &place).await?;
    assert_eq!(path2, Transport::Tcp);
    assert_eq!(r1_dup, r1);
    assert_eq!(auth.placements()?, 1);

    // 同一 OpId 携带不同载荷必须被拒绝。
    let conflict = AuthorityCommand::PlaceBlock {
        pos: [2, 3, 4],
        block: "base:sand".into(),
    };
    assert!(client
        .submit_command(Mode::Tcp, OpId(10), &conflict)
        .await
        .is_err());
    assert_eq!(auth.placements()?, 1);

    // 不开后台定时推进：放置命令自己发布一个新修订，客户端恰好落后一个修订才能拿到增量；
    // 定时推进在慢机器上会多发布几个修订，只能回完整快照。
    // 增量同步应返回 Delta 且包含新放置的 base:stone。
    let (_, how2, v2) = client
        .fetch_scene(
            Mode::Tcp,
            OpId(2),
            POS,
            Some(&v1),
            &blocks,
            Some(&cli_items),
        )
        .await?;
    assert_eq!(how2, Transfer::Delta);
    assert_eq!(v2.scene().chunk.get(LocalPos::new(2, 3, 4)), BlockId(1));

    // 在安全边界落盘并模拟重启，验证方块持久化和跨重启 OpId 幂等回放。
    auth.save_at_boundary(&save_dir)?;
    handle.abort();

    let auth2 = AuthorityService::open(AuthorityConfig::new(&save_dir, make_grants()?))?;
    let server2 = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth2.clone());
    let addr2 = server2.local_addr();
    let handle2 = tokio::spawn(server2.run());

    let mut client2 = LiveClient::new(addr2, trust, TICKET);
    let (_, r1_after_restart) = client2.submit_command(Mode::Tcp, OpId(10), &place).await?;
    assert_eq!(r1_after_restart, r1);
    assert_eq!(auth2.placements()?, 1);

    // 通过内置 Outbox 分配新 OpId 再次放置方块。
    let (_, op_new, r2) = client2
        .place_block(Mode::Tcp, [5, 0, 1], "base:sand")
        .await?;
    assert_eq!(op_new, OpId(1));
    assert_eq!(r2.placements, 2);
    let (_, _, r3) = client2
        .place_block(Mode::Tcp, [2, 3, 4], "base:air")
        .await?;
    assert_eq!(r3.placements, 3);
    let (_, roster) = client2.fetch_roster(Mode::Tcp).await?;
    assert_eq!(roster.players, vec![PlayerId(7)]);
    assert_eq!(roster, auth2.roster()?);
    let (_, _, v3) = client2
        .fetch_scene(Mode::Tcp, OpId(1), POS, None, &blocks, Some(&cli_items))
        .await?;
    assert_eq!(v3.scene().chunk.get(LocalPos::new(2, 3, 4)), BlockId(0));
    assert_eq!(v3.scene().chunk.get(LocalPos::new(5, 0, 1)), BlockId(2));
    handle2.abort();
    Ok(())
}

#[test]
fn cli_live_server_and_place_command_roundtrip() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let save_dir = dir.path().join("save");
    create_save(&save_dir)?;
    fs::write(
        dir.path().join("names"),
        "base:air\nbase:stone\nbase:sand\n",
    )?;
    fs::write(dir.path().join("ticket"), TICKET)?;
    let mut token = String::new();
    for b in hash_ticket(&TICKET) {
        write!(token, "{b:02x}")?;
    }
    fs::write(
        dir.path().join("access"),
        format!("revision 1\n{token} 7 3 0 0 0\n"),
    )?;

    let mut running = Running(
        Command::new(BIN)
            .current_dir(dir.path())
            .args([
                "live",
                "127.0.0.1:0",
                "auto",
                "id",
                "--world",
                "save",
                "--access",
                "access",
            ])
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut ready = String::new();
    BufReader::new(running.0.stdout.take().unwrap()).read_line(&mut ready)?;
    let parts: Vec<_> = ready.split_ascii_whitespace().collect();
    ensure!(
        parts.len() == 7 && parts[0] == "READY" && parts[5] == "THREADS",
        "{ready}"
    );
    let (addr, pin) = (parts[1], parts[4]);

    let first = Command::new(BIN)
        .current_dir(dir.path())
        .args([
            "place",
            addr,
            "quic",
            "player",
            "--pin",
            pin,
            "--ticket",
            "ticket",
            "5",
            "1",
            "2",
            "3",
            "base:stone",
        ])
        .output()?;
    ensure!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let first_out = String::from_utf8(first.stdout)?;
    assert!(first_out.contains("placements=1"), "{first_out}");

    let dup = Command::new(BIN)
        .current_dir(dir.path())
        .args([
            "place",
            addr,
            "tcp",
            "player",
            "--pin",
            pin,
            "--ticket",
            "ticket",
            "5",
            "1",
            "2",
            "3",
            "base:stone",
        ])
        .output()?;
    ensure!(
        dup.status.success(),
        "{}",
        String::from_utf8_lossy(&dup.stderr)
    );
    let dup_out = String::from_utf8(dup.stdout)?;
    assert!(dup_out.contains("placements=1"), "{dup_out}");
    Ok(())
}
