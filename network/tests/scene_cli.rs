//! 启动真实服务进程，经两种传输验证存档区块、可见实体、权限和跨协议重试。
use anyhow::{ensure, Result};
use aws_lc_rs::digest::{digest, SHA256};
use mw_mod_drops::{DropsModule, DropsSystem, DROPS_ID};
use mw_network::{sync::Client, trust::Trust, Mode, Transport};
use mw_runtime::{ModuleSet, RawCmd, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::{
    fmt::Write,
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
};

const BIN: &str = env!("CARGO_BIN_EXE_mw-network");
const TICKET: [u8; 32] = [47; 32];
const POS: ChunkPos = ChunkPos::new(-1, 0, 0);

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn save(home: &Path, legacy: bool) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut store = DirStore::create_legacy(home.join("save"), &blocks, WorldMeta::default())?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::from_index(19), BlockId(1));
    store.put(POS, &chunk);
    store.put(ChunkPos::new(0, 0, 0), &Chunk::default());
    store.flush()?;
    if legacy {
        let mut d = DropsSystem::empty();
        d.spawn([-0.5, 2., 3.], [0.; 3], 7, 4, 0.);
        d.spawn([0., 2., 3.], [0.; 3], 5, 9, 0.);
        store.write_state("drops", &d.legacy_bytes())?;
    } else {
        let mut modules = ModuleSet::new();
        modules.add(DropsModule);
        let mut world = modules.build(WorldConfig::default()).unwrap();
        for (op, payload) in [
            (1, "spawn -500 2000 3000 0 0 0 7 4 0"),
            (2, "spawn 0 2000 3000 0 0 0 5 9 0"),
        ] {
            world
                .submit(RawCmd {
                    target: DROPS_ID.into(),
                    player: 1,
                    op,
                    expected_revision: op - 1,
                    payload: payload.as_bytes().to_vec(),
                })
                .unwrap();
        }
        world.save(&mut store).unwrap();
    }
    fs::write(home.join("names"), "base:air\nbase:stone\n")?;
    fs::write(home.join("ticket"), TICKET)?;
    let mut token = String::new();
    for byte in digest(&SHA256, &TICKET).as_ref() {
        write!(token, "{byte:02x}")?;
    }
    fs::write(
        home.join("access"),
        format!("revision 7\n{token} 3 11 -1 0 0\n"),
    )?;
    Ok(blocks)
}

fn server(home: &Path) -> Command {
    let mut server = Command::new(BIN);
    server.current_dir(home).args([
        "serve",
        "127.0.0.1:0",
        "auto",
        "identity",
        "--world",
        "save",
        "--access",
        "access",
    ]);
    server
}

#[tokio::test]
async fn serve_saved_chunk_and_real_drops_over_both_transports() -> Result<()> {
    for legacy in [true, false] {
        let dir = tempfile::tempdir()?;
        let blocks = save(dir.path(), legacy)?;
        let mut running = Running(server(dir.path()).stdout(Stdio::piped()).spawn()?);
        let mut ready = String::new();
        BufReader::new(running.0.stdout.take().unwrap()).read_line(&mut ready)?;
        let parts: Vec<_> = ready.split_ascii_whitespace().collect();
        ensure!(parts.len() == 5 && parts[0] == "READY", "{ready}");
        let (addr, pin) = (parts[1], parts[4]);
        let trust = Trust::Pinned(pin.into());
        let client = Client::new(addr.parse()?, trust.clone(), TICKET);
        let (path, _, first) = client
            .fetch(Mode::Quic, OpId(1), POS, None, &blocks)
            .await?;
        assert_eq!(path, Transport::Quic);
        assert_eq!(first.scene().revision, 7);
        assert_eq!(
            first.scene().chunk.get(LocalPos::from_index(19)),
            BlockId(1)
        );
        assert_eq!(first.scene().entities.len(), 1);
        let d = first.scene().entities.values().next().unwrap();
        assert_eq!(d.pos, [-500, 2000, 3000]);
        assert_eq!(first.drop_item_name(d), Some("base:legacy_item_7"));
        assert_eq!(d.data, [1, 0, 0, 0, 4, 0, 0, 0]);
        let reordered_items = vec![
            "base:legacy_item_7".to_owned(),
            "base:other".to_owned(),
            "base:legacy_item_5".to_owned(),
        ];
        let (_, _, mapped) = client
            .fetch_with_items(Mode::Tcp, OpId(9), POS, None, &blocks, &reordered_items)
            .await?;
        let dm = mapped.scene().entities.values().next().unwrap();
        assert_eq!(mapped.drop_item_name(dm), Some("base:legacy_item_7"));
        assert_eq!(dm.data, [0, 0, 0, 0, 4, 0, 0, 0]);
        let (path, _, again) = client.fetch(Mode::Tcp, OpId(1), POS, None, &blocks).await?;
        assert_eq!(path, Transport::Tcp);
        assert_eq!(again, first);
        assert!(client
            .fetch(Mode::Tcp, OpId(1), POS, Some(&first), &blocks)
            .await
            .is_err());
        assert!(client
            .fetch(Mode::Quic, OpId(2), ChunkPos::new(0, 0, 0), None, &blocks)
            .await
            .is_err());
        let denied = Client::new(addr.parse()?, trust, [2; 32]);
        assert!(denied
            .fetch(Mode::Tcp, OpId(2), POS, None, &blocks)
            .await
            .is_err());
        for (mode, label) in [("tcp", "Tcp"), ("quic", "Quic")] {
            let out = Command::new(BIN)
                .current_dir(dir.path())
                .args([
                    "scene", addr, mode, "player", "--pin", pin, "--table", "names", "--ticket",
                    "ticket", "2", "-1", "0", "0",
                ])
                .output()?;
            ensure!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(
                String::from_utf8(out.stdout)?.trim(),
                format!("SCENE {label} Full revision=7 blocks=1 entities=1")
            );
        }
    }
    Ok(())
}

#[test]
fn corrupt_drop_domain_does_not_modify_the_source_save() -> Result<()> {
    let dir = tempfile::tempdir()?;
    save(dir.path(), true)?;
    let drops = dir.path().join("save/state.drops.mws");
    fs::write(&drops, b"broken")?;
    let out = server(dir.path()).output()?;
    assert!(!out.status.success());
    assert_eq!(fs::read(drops)?, b"broken");
    Ok(())
}

#[tokio::test]
async fn serve_double_buffered_alt_slot_and_reject_corrupt_active_slot() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let blocks = save(dir.path(), false)?;
    let mut store = DirStore::open(dir.path().join("save"), &blocks)?;
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world.load(&mut store).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 3,
            expected_revision: 2,
            payload: b"spawn -250 2000 3000 0 0 0 9 3 0".to_vec(),
        })
        .unwrap();
    // 第二次保存将活跃槽位切换至 slot 1（state.base-drops_alt.mws）。
    world.save(&mut store).unwrap();
    let alt_path = dir.path().join("save/state.base-drops_alt.mws");
    let slot0_path = dir.path().join("save/state.base-drops.mws");
    ensure!(alt_path.try_exists()?, "expected alt slot file");
    // 损坏非活跃的 slot 0 不得影响发布活跃的 slot 1。
    fs::write(&slot0_path, b"stale-corrupt")?;

    let mut running = Running(server(dir.path()).stdout(Stdio::piped()).spawn()?);
    let mut ready = String::new();
    BufReader::new(running.0.stdout.take().unwrap()).read_line(&mut ready)?;
    let parts: Vec<_> = ready.split_ascii_whitespace().collect();
    ensure!(parts.len() == 5 && parts[0] == "READY", "{ready}");
    let client = Client::new(parts[1].parse()?, Trust::Pinned(parts[4].into()), TICKET);
    let (_, _, scene) = client.fetch(Mode::Tcp, OpId(1), POS, None, &blocks).await?;
    assert_eq!(scene.scene().entities.len(), 2);
    drop(running);

    // 损坏活跃的 slot 1 必须拒绝发布，且不得改动源存档。
    fs::write(&alt_path, b"corrupt-active")?;
    let out = server(dir.path()).output()?;
    assert!(!out.status.success());
    assert_eq!(fs::read(&alt_path)?, b"corrupt-active");
    Ok(())
}

#[test]
fn corrupt_base_drops_domain_and_chunk_file_are_rejected_unchanged() -> Result<()> {
    for (legacy, rel) in [
        (false, "save/state.base-drops.mws"),
        (false, "save/r.-1.0.0.mwr"),
    ] {
        let dir = tempfile::tempdir()?;
        save(dir.path(), legacy)?;
        let target = dir.path().join(rel);
        ensure!(target.try_exists()?, "missing {rel}");
        fs::write(&target, b"broken-file")?;
        let out = server(dir.path()).output()?;
        assert!(!out.status.success(), "{rel}");
        assert_eq!(fs::read(&target)?, b"broken-file", "{rel}");
    }
    Ok(())
}

#[tokio::test]
async fn player_a_ticket_cannot_read_player_b_authorized_chunk() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let blocks = save(dir.path(), false)?;
    let ticket_b = [91u8; 32];
    let hex = |t: &[u8; 32]| {
        digest(&SHA256, t)
            .as_ref()
            .iter()
            .fold(String::new(), |mut s, b| {
                let _ = write!(s, "{b:02x}");
                s
            })
    };
    let pos_b = ChunkPos::new(0, 0, 0);
    fs::write(
        dir.path().join("access"),
        format!(
            "revision 7\n{} 3 11 -1 0 0\n{} 4 12 0 0 0\n",
            hex(&TICKET),
            hex(&ticket_b)
        ),
    )?;
    let mut running = Running(server(dir.path()).stdout(Stdio::piped()).spawn()?);
    let mut ready = String::new();
    BufReader::new(running.0.stdout.take().unwrap()).read_line(&mut ready)?;
    let parts: Vec<_> = ready.split_ascii_whitespace().collect();
    ensure!(parts.len() == 5 && parts[0] == "READY", "{ready}");
    let (addr, trust) = (parts[1].parse()?, Trust::Pinned(parts[4].into()));
    let client_a = Client::new(addr, trust.clone(), TICKET);
    let client_b = Client::new(addr, trust, ticket_b);
    assert!(client_a
        .fetch(Mode::Tcp, OpId(1), POS, None, &blocks)
        .await
        .is_ok());
    assert!(client_b
        .fetch(Mode::Tcp, OpId(1), pos_b, None, &blocks)
        .await
        .is_ok());
    assert!(client_a
        .fetch(Mode::Tcp, OpId(2), pos_b, None, &blocks)
        .await
        .is_err());
    assert!(client_b
        .fetch(Mode::Tcp, OpId(2), POS, None, &blocks)
        .await
        .is_err());
    Ok(())
}
