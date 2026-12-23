//! 两条真实传输都先验证授权，再挂载。坏区域和未获授权的位置不得被生成覆盖。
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
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use mw_worldgen::{Palette, WorldGen};
use std::fs;
const TICKET: [u8; 32] = [7; 32];
const PLAYER: PlayerId = PlayerId(1);
const SPAWN: ChunkPos = ChunkPos::new(0, 0, 0);

fn make(path: &std::path::Path, gen: bool) -> Result<(Registry, AuthorityGrants)> {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    let meta = WorldMeta {
        seed: 123,
        ..Default::default()
    };
    let mut store = if gen {
        DirStore::create_generational(path, &reg, meta)?
    } else {
        DirStore::create_legacy(path, &reg, meta)?
    };
    let mut floor = Chunk::default();
    floor.set(LocalPos::new(1, 0, 1), reg.lookup("base:stone").unwrap());
    store.put(SPAWN, &floor);
    store.flush()?;
    let mut key = String::new();
    use std::fmt::Write;
    for b in hash_ticket(&TICKET) {
        write!(key, "{b:02x}")?;
    }
    let file = path.join("access");
    fs::write(&file,format!("revision 1\n{key} 1 1 0 0 0\nregion 1 edit -32 -2 -3 32 2 3\nregion 1 deny -3 -2 0 -3 2 0\nregion 1 read -5 0 4 5 0 4\nallow 1 give\n"))?;
    let mut grants = AuthorityGrants::from_access_file(&file)?.1;
    // 下面按水平 8、上下 4 的范围摆位置。
    grants.set_view_radius([8, 4]);
    Ok((reg, grants))
}

#[tokio::test]
async fn authenticated_travel_coalesces_then_preserves_edits() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("world");
    let (reg, grants) = make(&dir, true)?;
    let authority = AuthorityService::open(AuthorityConfig::new(&dir, grants.clone()))?;
    let id = Identity::load_or_create(&tmp.path().join("id"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(authority.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let server = tokio::spawn(server.run());
    let pos = ChunkPos::new(-4, 0, 0);
    assert!(authority.prepare_chunk(TICKET, pos).await.is_err());
    grants.track_position(PLAYER, [1., 1., 1.]);
    assert!(authority.prepare_chunk([0; 32], pos).await.is_err());
    assert!(client
        .prepare_chunk(Mode::Tcp, ChunkPos::new(-3, 0, 0))
        .await
        .is_err());
    assert!(client
        .prepare_chunk(Mode::Quic, ChunkPos::new(9, 0, 0))
        .await
        .is_err());
    let (a, b) = tokio::join!(
        client.prepare_chunk(Mode::Tcp, pos),
        client.prepare_chunk(Mode::Quic, pos)
    );
    a?;
    b?;
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(1), pos, None, &reg, None)
        .await?;
    let palette = Palette::register(&mut Registry::new()).unwrap();
    assert!(view
        .scene()
        .chunk
        .iter()
        .eq(WorldGen::standard(123, palette).chunk(pos).iter()));
    let read = ChunkPos::new(0, 0, 4);
    client.prepare_chunk(Mode::Tcp, read).await?;
    let cmd = |x, z| AuthorityCommand::PlaceBlock {
        pos: [x, 5, z],
        block: "base:sand".into(),
    };
    // 放置消耗背包物品，且触达以服务端权威位姿为准：远处的两处编辑都被拒，出生点旁的编辑成功。
    client
        .submit_server_command(Mode::Tcp, OpId(1), "/give base:sand 3")
        .await?;
    for (op, x, z) in [(20, 0, 64), (22, -64, 0)] {
        assert!(client
            .submit_command(Mode::Tcp, OpId(op), &cmd(x, z))
            .await
            .is_err());
    }
    client
        .submit_command(Mode::Quic, OpId(21), &cmd(1, 2))
        .await?;
    authority.save_at_boundary(&dir)?;
    grants.track_position(PLAYER, [96., 2., 0.]);
    assert!(authority.prepare_chunk(TICKET, pos).await.is_err());
    authority
        .prepare_chunk(TICKET, ChunkPos::new(12, 0, 0))
        .await?;
    grants.clear_position(PLAYER);
    assert!(client.prepare_chunk(Mode::Tcp, pos).await.is_err());
    server.abort();
    let _ = server.await;
    drop(authority);
    let restart = AuthorityService::open(AuthorityConfig::new(&dir, grants.clone()))?;
    grants.track_position(PLAYER, [0.; 3]);
    restart.prepare_chunk(TICKET, pos).await?;
    let store = DirStore::open_readonly(&dir, &reg)?;
    assert_eq!(
        store
            .read_checked(SPAWN)?
            .unwrap()
            .get(LocalPos::new(1, 5, 2)),
        reg.lookup("base:sand").unwrap()
    );
    Ok(())
}

#[tokio::test]
async fn corrupt_region_is_not_a_generation_request() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let (_, grants) = make(tmp.path(), false)?;
    let auth = AuthorityService::open(AuthorityConfig::new(tmp.path(), grants.clone()))?;
    grants.track_position(PLAYER, [0.; 3]);
    let file = tmp.path().join("r.-1.0.0.mwr");
    fs::write(&file, b"broken")?;
    assert!(auth
        .prepare_chunk(TICKET, ChunkPos::new(-1, 0, 0))
        .await
        .is_err());
    assert_eq!(fs::read(file)?, b"broken");
    Ok(())
}

/// 开服后才载入的地形也要带水色与降水标记，否则联机时远处的水一律原色、雪原下雨。
#[tokio::test]
async fn terrain_loaded_later_carries_its_climate() -> Result<()> {
    use mw_worldgen::water_tone::chunk_water_tones;
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("world");
    let (reg, grants) = make(&dir, true)?;
    let pos = (-32..=32)
        .map(|x| ChunkPos::new(x, 1, 1))
        .find(|&p| chunk_water_tones(123, p).is_some())
        .expect("这个种子附近全是原色");
    let authority = AuthorityService::open(AuthorityConfig::new(&dir, grants.clone()))?;
    let id = Identity::load_or_create(&tmp.path().join("id"))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(authority);
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let server = tokio::spawn(server.run());
    let at = pos.origin();
    grants.track_position(PLAYER, [at.x as f32 + 1., 17., at.z as f32 + 1.]);
    client.prepare_chunk(Mode::Tcp, pos).await?;
    let (_, _, view) = client
        .fetch_scene(Mode::Tcp, OpId(1), pos, None, &reg, None)
        .await?;
    assert_eq!(view.scene().tones, chunk_water_tones(123, pos));
    server.abort();
    Ok(())
}
