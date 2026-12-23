//! 交接日志：崩溃（未到存档边界就丢掉服务）后按序重放，原操作号重试得到原结果，
//! 与回执账本的幂等语义一致。覆盖背包、放置、挖掘、拾取与服务端 /give、/setblock。

use anyhow::Result;
use mw_mod_drops::{DropsModule, DROPS_ID};
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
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
use support::{give, stored_count, POS};

const A: [u8; 32] = [41; 32];
const STONE: BlockId = BlockId(1);
const SAND: BlockId = BlockId(2);

/// 出生点地面在 (0,0,0)，脚底 (0.5,1,0.5)。沙在 (2,1,0) 与超出触达的 (12,1,0)，石头在 (1,1,2)。
/// 掉落堆在 (1.0,1.5,1.5) 米，5 件铁矿。
fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    blocks.register(BlockDef::solid("base:sand", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [(
            "items.names".into(),
            "base:copper_ore,base:iron_ore,base:sand,base:cobble".into(),
        )]
        .into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for (at, id) in [
        ((0, 0, 0), STONE),
        ((1, 0, 1), STONE),
        ((2, 1, 0), SAND),
        ((1, 1, 2), STONE),
        ((12, 1, 0), SAND),
    ] {
        chunk.set(LocalPos::new(at.0, at.1, at.2), id);
    }
    store.begin_batch();
    store.put(POS, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 1000 1500 1500 0 0 0 1 5 0".to_vec(),
        })
        .unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

async fn start(dir: &Path, id: &Identity) -> Result<Up> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&A), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give, CommandPerm::SetBlock]);
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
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

fn select(slot: u16) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind: 3,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

fn dig(pos: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::Break {
        pos,
        face: 2,
        expect_chunk_rev: 0,
    }
}

fn place(at: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::PlaceBlock {
        pos: at,
        block: "base:stone".into(),
    }
}

async fn block(up: &Up, blocks: &Registry, op: u64, at: (u8, u8, u8)) -> Result<BlockId> {
    let (_, _, view) = up
        .client
        .fetch_scene(Mode::Tcp, OpId(op), POS, None, blocks, None)
        .await?;
    Ok(view.scene().chunk.get(LocalPos::new(at.0, at.1, at.2)))
}

#[tokio::test]
async fn crash_before_boundary_replays_in_order_and_retries_get_original_results() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let up = start(&dir, &id).await?;
    let c = &up.client;
    give(c, 1, "stone", 3).await?;
    let (_, sel) = c.submit_command(Mode::Quic, OpId(1), &select(3)).await?;
    let (_, dug) = c
        .submit_command(Mode::Tcp, OpId(2), &dig([2, 1, 0]))
        .await?;
    let (_, placed) = c
        .submit_command(Mode::Quic, OpId(3), &place([3, 1, 0]))
        .await?;
    let (_, view_before) = (0, block(&up, &blocks, 900, (3, 1, 0)).await?);
    assert_eq!(view_before, STONE);
    // 拾取掉落堆（跨分片交接，写完落盘）。
    let (_, _, scene) = c
        .fetch_scene(Mode::Tcp, OpId(901), POS, None, &blocks, None)
        .await?;
    let pile = scene.drops().next().expect("one pile").id;
    let take = AuthorityCommand::Pickup {
        drop_id: pile,
        expect_drop_rev: 0,
    };
    let (_, picked) = c.submit_command(Mode::Quic, OpId(4), &take).await?;
    c.submit_server_command(Mode::Tcp, OpId(2), "/setblock 4 1 0 base:sand")
        .await?;
    // 被拒的请求封存为未执行。
    let far = dig([12, 1, 0]);
    assert!(c.submit_command(Mode::Quic, OpId(5), &far).await.is_err());
    crash(up).await;

    let up = start(&dir, &id).await?;
    let c = &up.client;
    assert_eq!(block(&up, &blocks, 910, (2, 1, 0)).await?, BlockId(0));
    assert_eq!(block(&up, &blocks, 911, (3, 1, 0)).await?, STONE);
    assert_eq!(block(&up, &blocks, 912, (4, 1, 0)).await?, SAND);
    // 原号重试：同一回执，不再执行。
    let (_, r) = c.submit_command(Mode::Tcp, OpId(1), &select(3)).await?;
    assert_eq!(r, sel);
    let (_, r) = c
        .submit_command(Mode::Tcp, OpId(2), &dig([2, 1, 0]))
        .await?;
    assert_eq!(r, dug);
    let (_, r) = c
        .submit_command(Mode::Quic, OpId(3), &place([3, 1, 0]))
        .await?;
    assert_eq!(r, placed);
    let (_, r) = c.submit_command(Mode::Tcp, OpId(4), &take).await?;
    assert_eq!(r, picked);
    // 封存的拒绝在重放后仍被拒。
    assert!(c.submit_command(Mode::Tcp, OpId(5), &far).await.is_err());
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(
        stored_count(&dir, &blocks, 7, "base:sand")?,
        0,
        "挖掘掉落留在地面"
    );
    assert_eq!(stored_count(&dir, &blocks, 7, "base:iron_ore")?, 5);
    assert_eq!(stored_count(&dir, &blocks, 7, "stone")?, 2);
    let (_, _, after_scene) = c
        .fetch_scene(Mode::Tcp, OpId(913), POS, None, &blocks, None)
        .await?;
    let sand_drops: Vec<_> = after_scene
        .drops()
        .filter(|d| d.item == "base:sand")
        .collect();
    assert_eq!(sand_drops.len(), 1, "重放后地面沙掉落保留且不重复");
    assert_eq!(sand_drops[0].count, 1);
    assert_eq!(sand_drops[0].pos_mm, [2500, 1500, 500]);
    crash(up).await;

    // 边界之后再崩溃：已含的记录不再重放，回执仍在。
    let up = start(&dir, &id).await?;
    let (_, r) = up.client.submit_command(Mode::Tcp, OpId(4), &take).await?;
    assert_eq!(r, picked);
    assert_eq!(block(&up, &blocks, 920, (3, 1, 0)).await?, STONE);
    up.handle.abort();
    Ok(())
}
