//! 联机挖掘非实心可见方块（草丛、花、火把、树苗、含水海草）及隔墙拒绝回归测试。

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
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockId, BlockRegistry, Chunk, LocalPos, Registry, AIR};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::POS;

const TICKET: [u8; 32] = [52; 32];

struct Fixture {
    blocks: Registry,
    grass: BlockId,
    lavender: BlockId,
    flower: BlockId,
    torch: BlockId,
    water: BlockId,
    seagrass: BlockId,
}

fn find(blocks: &Registry, name: &str) -> Result<BlockId> {
    blocks
        .lookup(name)
        .ok_or_else(|| anyhow::anyhow!("missing {name}"))
}

fn make_save(dir: &Path) -> Result<Fixture> {
    let mut blocks = Registry::new();
    let palette = mw_worldgen::Palette::register(&mut blocks).map_err(|e| anyhow::anyhow!(e))?;
    mw_sandbox::blocks::register_basic_blocks(&mut blocks).map_err(|e| anyhow::anyhow!(e))?;
    let stone = palette.stone;
    let grass = find(&blocks, "base:grass_tuft")?;
    let lavender = find(&blocks, "base:lavender")?;
    let flower = find(&blocks, "base:flower_blue")?;
    let torch = find(&blocks, "base:torch_floor")?;
    let water = find(&blocks, "base:water")?;
    let seagrass = find(&blocks, "base:sea_grass")?;

    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..=3 {
        chunk.set(LocalPos::new(x, 0, 0), stone);
        chunk.set(LocalPos::new(x, 0, 1), stone);
    }
    chunk.set(LocalPos::new(1, 1, 0), grass);
    chunk.set(LocalPos::new(2, 1, 0), lavender);
    chunk.set(LocalPos::new(1, 1, 1), torch);
    chunk.set(LocalPos::new(2, 1, 1), flower);
    chunk.set(LocalPos::new(0, 1, 2), stone);
    chunk.set(LocalPos::new(0, 2, 2), stone);
    chunk.set(LocalPos::new(0, 1, 3), grass);
    chunk.set(LocalPos::new(3, 1, 0), water);
    chunk.set(LocalPos::new(3, 1, 1), seagrass);
    store.begin_batch();
    store.put(POS, &chunk);
    store.flush()?;
    Ok(Fixture {
        blocks,
        grass,
        lavender,
        flower,
        torch,
        water,
        seagrass,
    })
}

fn dig(pos: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::Break {
        pos,
        face: 2,
        expect_chunk_rev: 0,
    }
}

#[tokio::test]
async fn server_breaks_non_solid_visible_blocks_and_blocks_behind_wall() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let fx = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth);
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let task = tokio::spawn(server.run());

    let cases = [
        (1, [1, 1, 0], fx.grass, AIR),
        (2, [2, 1, 0], fx.lavender, AIR),
        (3, [1, 1, 1], fx.torch, AIR),
        (4, [2, 1, 1], fx.flower, AIR),
        (5, [3, 1, 1], fx.seagrass, fx.water),
    ];
    for (op, pos, before, after) in cases {
        let (_, _, view) = client
            .fetch_scene(Mode::Tcp, OpId(100 + op), POS, None, &fx.blocks, None)
            .await?;
        assert_eq!(
            view.scene()
                .chunk
                .get(LocalPos::new(pos[0] as u8, pos[1] as u8, pos[2] as u8)),
            before
        );
        client
            .submit_command(Mode::Tcp, OpId(op), &dig(pos))
            .await
            .map_err(|e| anyhow::anyhow!("break {pos:?} failed: {e}"))?;
        let (_, _, view) = client
            .fetch_scene(Mode::Tcp, OpId(200 + op), POS, None, &fx.blocks, None)
            .await?;
        assert_eq!(
            view.scene()
                .chunk
                .get(LocalPos::new(pos[0] as u8, pos[1] as u8, pos[2] as u8)),
            after
        );
    }

    // 隔着两格高的实心石墙 [0,1..=2,2] 的草丛 [0,1,3] 仍须被拒绝。
    assert!(client
        .submit_command(Mode::Tcp, OpId(10), &dig([0, 1, 3]))
        .await
        .is_err());
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(300), POS, None, &fx.blocks, None)
        .await?;
    assert_eq!(view.scene().chunk.get(LocalPos::new(0, 1, 3)), fx.grass);

    task.abort();
    Ok(())
}
