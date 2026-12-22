//! 联机升降台：同一纵列里两块台之间的位移被认可，没有台的高度仍按速度预算拒绝。

use anyhow::{anyhow, Result};
use mw_network::{
    authority::{LiftDir, LiveClient, PlayerMove, PlayerPose},
    identity::Identity,
    Mode,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::life::{grants, start_with};

fn make_save(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    for n in ["base:stone", "base:lift_pad"] {
        blocks
            .register(BlockDef::solid(n, 1))
            .map_err(|e| anyhow!(e))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |x: u8, y: u8, z: u8, name: &str| {
        chunk.set(LocalPos::new(x, y, z), blocks.lookup(name).expect("named"));
    };
    for x in 0..16 {
        for z in 0..16 {
            put(x, 0, z, "base:stone");
        }
    }
    put(0, 1, 1, "base:lift_pad");
    put(0, 12, 1, "base:lift_pad");
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush()?;
    Ok(())
}

async fn step(c: &LiveClient, lease: u64, sequence: u64, pose: PlayerPose) -> Result<[f32; 3]> {
    let update = PlayerMove {
        lease,
        sequence,
        pose: Some(pose),
    };
    Ok(c.update_presence(Mode::Tcp, update).await?.1.pose.feet)
}

#[tokio::test]
async fn only_a_pad_in_the_same_column_lets_a_player_jump_floors() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = start_with(&dir, &id, grants(false)?, |_| ()).await?.0;
    let c = &u.client;
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let report = |y: f32, lift| PlayerPose {
        feet: [0.5, y, 1.5],
        lift,
        ..here.pose
    };
    let at = |y: f32| report(y, None);
    // 走上第一层的台。
    assert_eq!(step(c, here.lease, 1, at(1.25)).await?, [0.5, 1.25, 1.5]);
    // 八格高处没有台：超出上升预算，位置不动。
    assert_eq!(step(c, here.lease, 2, at(8.25)).await?, [0.5, 1.25, 1.5]);
    // 十二层有台，但没报方向、或报的是潜行下行：都不认。
    assert_eq!(step(c, here.lease, 3, at(12.25)).await?, [0.5, 1.25, 1.5]);
    let sneak = report(12.25, Some(LiftDir::Down));
    assert_eq!(step(c, here.lease, 4, sneak).await?, [0.5, 1.25, 1.5]);
    // 跳跃上行：直接到达。
    let jump = report(12.25, Some(LiftDir::Up));
    assert_eq!(step(c, here.lease, 5, jump).await?, [0.5, 12.25, 1.5]);
    // 回程要报潜行，报跳跃不认。
    let wrong = report(1.25, Some(LiftDir::Up));
    assert_eq!(step(c, here.lease, 6, wrong).await?, [0.5, 12.25, 1.5]);
    let down = report(1.25, Some(LiftDir::Down));
    assert_eq!(step(c, here.lease, 7, down).await?, [0.5, 1.25, 1.5]);
    u.handle.abort();
    Ok(())
}
