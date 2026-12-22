//! 联机木船：放船扣物品，上船后船跟着乘坐者的位姿走，别人不能收走乘坐中的船。

use anyhow::{anyhow, Result};
use mw_network::{
    authority::{AuthorityCommand, LiveClient, PlayerMove, PlayerPose, WildActor, WildlifeClient},
    identity::Identity,
    Mode,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::Up;
use support::life::{grants, start_with};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };

/// z ≥ 2 是一格深的水道，出生点一侧是石岸。
fn make_save(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    for n in ["base:stone", "base:water"] {
        let mut def = BlockDef::solid(n, 1);
        def.solid = n != "base:water";
        blocks.register(def).map_err(|e| anyhow!(e))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..16u8 {
        for z in 0..16u8 {
            chunk.set(LocalPos::new(x, 0, z), blocks.lookup("base:stone").unwrap());
            if z >= 2 {
                chunk.set(LocalPos::new(x, 1, z), blocks.lookup("base:water").unwrap());
            }
        }
    }
    store.begin_batch();
    store.put(HOME, &chunk);
    store.flush()?;
    Ok(())
}

async fn boats(c: &LiveClient, mirror: &mut WildlifeClient) -> Result<Vec<WildActor>> {
    c.fetch_wildlife(Mode::Tcp, mirror, &[HOME]).await?;
    let view = mirror.view().ok_or_else(|| anyhow!("no view"))?;
    Ok(view
        .actors
        .into_iter()
        .filter(|a| a.kind == "base:boat")
        .collect())
}

fn boat(op: u8, id: u64, pos_mm: [i32; 3]) -> AuthorityCommand {
    AuthorityCommand::Boat { op, id, pos_mm }
}

#[tokio::test]
async fn a_boat_is_placed_ridden_and_taken_back() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u: Up = start_with(&dir, &id, grants(false)?, |_| ()).await?.0;
    let c = &u.client;
    let send = |op: u64, cmd: AuthorityCommand| async move {
        c.submit_command(Mode::Tcp, OpId(op), &cmd).await
    };
    let mut mirror = WildlifeClient::default();
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let mut sequence = 0;
    let mut walk = |feet: [f32; 3]| {
        sequence += 1;
        PlayerMove {
            lease: here.lease,
            sequence,
            pose: Some(PlayerPose { feet, ..here.pose }),
        }
    };
    c.update_presence(Mode::Tcp, walk([0.5, 1.0, 0.6])).await?;

    let water = [500, 1750, 3000];
    // 手里没有船放不了。
    assert!(send(2, boat(0, 0, water)).await.is_err());
    c.submit_server_command(Mode::Tcp, OpId(3), "/give boat")
        .await?;
    send(4, boat(0, 0, water)).await?;
    let placed = boats(c, &mut mirror).await?;
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].pos_mm, water);
    let ship = placed[0].id;
    // 唯一的一条已经放出去了。
    assert!(send(5, boat(0, 0, water)).await.is_err());

    send(6, boat(1, ship, [0; 3])).await?;
    for feet in [[0.5, 1.85, 2.0], [0.5, 1.85, 3.0], [0.5, 1.85, 4.0]] {
        for _ in 0..10 {
            u.auth.tick()?;
        }
        let (_, at) = c.update_presence(Mode::Tcp, walk(feet)).await?;
        assert_eq!(at.pose.feet, feet);
    }
    let moved = boats(c, &mut mirror).await?;
    assert_eq!(moved[0].pos_mm, [500, 1750, 4000]);

    send(7, boat(2, ship, [0; 3])).await?;
    for _ in 0..10 {
        u.auth.tick()?;
    }
    // 下船后再走动，船留在原处。
    c.update_presence(Mode::Tcp, walk([0.5, 1.85, 3.0])).await?;
    assert_eq!(boats(c, &mut mirror).await?[0].pos_mm, [500, 1750, 4000]);
    send(8, boat(3, ship, [0; 3])).await?;
    assert!(boats(c, &mut mirror).await?.is_empty());
    // 收回来的船可以再放一次。
    send(9, boat(0, 0, water)).await?;
    assert_eq!(boats(c, &mut mirror).await?.len(), 1);
    u.handle.abort();
    Ok(())
}
