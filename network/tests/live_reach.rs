//! 联机权威极限触达距离回归测试：近面在触达距离内但中心超距的方块应可破坏，最近点超距的方块应拒绝。

use anyhow::Result;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandOutcome, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry, AIR};
use std::path::Path;

const POS: ChunkPos = ChunkPos::new(0, 0, 0);
const TICKET: [u8; 32] = [63; 32];
const STONE: BlockId = BlockId(1);

fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), STONE);
    // 玩家出生点在 (0.5, y, 0.5)，y ∈ {0.0, 1.0}，眼高 1.62：
    // - [5, 3, 0] 最近点距眼位 <= 4.71 <= 5.0，方块中心距眼位 >= 5.014 > 5.0。
    // - [6, 2, 0] 最近点 X 分量至少 5.5 > 5.0，应当被拒绝。
    chunk.set(LocalPos::new(5, 3, 0), STONE);
    chunk.set(LocalPos::new(6, 2, 0), STONE);
    store.begin_batch();
    store.put(POS, &chunk);
    store.flush()?;
    Ok(blocks)
}

fn dig(pos: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::Break {
        pos,
        face: 1,
        expect_chunk_rev: 0,
    }
}

#[tokio::test]
async fn server_breaks_extreme_reach_block_and_rejects_beyond_nearest_point() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth);
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let task = tokio::spawn(server.run());

    let near = dig([5, 3, 0]);
    let (_, receipt) = client.submit_command(Mode::Tcp, OpId(1), &near).await?;
    assert_eq!(receipt.chunk, POS);
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(10), POS, None, &blocks, None)
        .await?;
    assert_eq!(view.scene().chunk.get(LocalPos::new(5, 3, 0)), AIR);

    let far = dig([6, 2, 0]);
    assert!(client
        .submit_command(Mode::Tcp, OpId(2), &far)
        .await
        .is_err());
    assert_eq!(
        client.query_command(Mode::Tcp, OpId(2), &far).await?,
        CommandOutcome::NotExecuted
    );
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(11), POS, None, &blocks, None)
        .await?;
    assert_eq!(view.scene().chunk.get(LocalPos::new(6, 2, 0)), STONE);

    task.abort();
    Ok(())
}
