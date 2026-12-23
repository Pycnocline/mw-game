//! 权威挖掘原子提交与掉落守恒回归：满包挖掘、400 ms 拾取延迟、双人抢拾与失败回滚。

use anyhow::Result;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

#[allow(dead_code)]
mod support;
use support::{stored_count, POS};

const A: [u8; 32] = [51; 32];
const B: [u8; 32] = [52; 32];
const STONE: BlockId = BlockId(1);
const SAND: BlockId = BlockId(2);

fn make_save(dir: &Path, fill_drops: bool) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:sand,base:cobble".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), STONE);
    chunk.set(LocalPos::new(1, 1, 0), SAND);
    store.begin_batch();
    store.put(POS, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    if fill_drops {
        for i in 0..512u64 {
            world
                .submit(RawCmd {
                    target: DROPS_ID.into(),
                    player: 1,
                    op: i + 1,
                    expected_revision: i,
                    payload: b"spawn 1000 1500 1500 0 0 0 0 1 0".to_vec(),
                })
                .unwrap();
        }
    }
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

async fn start(
    dir: &Path,
    id: &Identity,
) -> Result<(
    Arc<AuthorityService>,
    LiveClient,
    LiveClient,
    tokio::task::JoinHandle<Result<()>>,
)> {
    let mut grants = AuthorityGrants::new();
    for (ticket, player) in [(A, 7), (B, 8)] {
        grants.grant(hash_ticket(&ticket), PlayerId(player), 1, POS)?;
    }
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let trust = Trust::Pinned(id.fingerprint());
    let a = LiveClient::new(addr, trust.clone(), A);
    let b = LiveClient::new(addr, trust, B);
    let task = tokio::spawn(server.run());
    Ok((auth, a, b, task))
}

#[tokio::test]
async fn drop_cap_full_rejects_mining_atomically_without_removing_block() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, true)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (auth, a, _, task) = start(&dir, &id).await?;
    let dig = AuthorityCommand::Break {
        pos: [1, 1, 0],
        face: 2,
        expect_chunk_rev: 0,
    };
    assert!(a.submit_command(Mode::Tcp, OpId(1), &dig).await.is_err());
    let (_, _, view) = a
        .fetch_scene(Mode::Tcp, OpId(10), POS, None, &blocks, None)
        .await?;
    assert_eq!(view.scene().chunk.get(LocalPos::new(1, 1, 0)), SAND);
    assert_eq!(view.drops().count(), 512);
    auth.save_at_boundary(&dir)?;
    assert_eq!(stored_count(&dir, &blocks, 7, "base:sand").unwrap_or(0), 0);
    task.abort();
    Ok(())
}

#[tokio::test]
async fn mined_drop_enforces_400ms_delay_and_single_winner_pickup() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir, false)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (auth, a, b, task) = start(&dir, &id).await?;
    let dig = AuthorityCommand::Break {
        pos: [1, 1, 0],
        face: 2,
        expect_chunk_rev: 0,
    };
    a.submit_command(Mode::Tcp, OpId(1), &dig).await?;
    let (_, _, view) = a
        .fetch_scene(Mode::Tcp, OpId(10), POS, None, &blocks, None)
        .await?;
    let drop = view
        .drops()
        .find(|d| d.item == "base:sand")
        .expect("sand drop");
    assert_eq!((drop.count, drop.pos_mm), (1, [1500, 1500, 500]));
    // 刚挖完仍在 400 ms 拾取延迟内，推进 7 刻（350 ms）后拾取仍须被拒。
    let take = AuthorityCommand::Pickup {
        drop_id: drop.id,
        expect_drop_rev: 0,
    };
    assert!(a.submit_command(Mode::Tcp, OpId(2), &take).await.is_err());
    for _ in 0..7 {
        auth.tick()?;
    }
    assert!(a.submit_command(Mode::Tcp, OpId(3), &take).await.is_err());
    // 再推进 2 刻（累计 450 ms >= 400 ms），双人抢拾只有一人拿到。
    for _ in 0..2 {
        auth.tick()?;
    }
    let (ra, rb) = tokio::join!(
        a.submit_command(Mode::Tcp, OpId(4), &take),
        b.submit_command(Mode::Tcp, OpId(1), &take)
    );
    assert_eq!(ra.is_ok() as u8 + rb.is_ok() as u8, 1, "{ra:?} {rb:?}");
    auth.save_at_boundary(&dir)?;
    let ca = stored_count(&dir, &blocks, 7, "base:sand").unwrap_or(0);
    let cb = stored_count(&dir, &blocks, 8, "base:sand").unwrap_or(0);
    assert_eq!(ca + cb, 1);
    task.abort();
    Ok(())
}
