//! 联机区域建造器：填充、扣料与换电池由服务端裁决，撤销记录经交接日志在崩溃后仍在。期望值手算。

use anyhow::{anyhow, Result};
use mw_network::{
    authority::{AuthorityCommand, CommandPerm, LiveClient, PlayerMove},
    identity::Identity,
    Mode,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::{crash, Up};
use support::life::{block_on_disk, grants, start_with};

/// 脚下一层泥土上方的 2×1×2 空地。
const BOX: [[i32; 3]; 2] = [[3, 1, 3], [4, 1, 4]];
const NEXT: [[i32; 3]; 2] = [[6, 1, 3], [6, 1, 3]];
const CELLS: [[i32; 3]; 4] = [[3, 1, 3], [3, 1, 4], [4, 1, 3], [4, 1, 4]];

fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    for n in ["base:stone", "base:dirt"] {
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
    for x in 0..16 {
        for z in 0..16 {
            let stone = blocks.lookup("base:stone").expect("stone");
            chunk.set(LocalPos::new(x, 0, z), stone);
        }
    }
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush()?;
    Ok(blocks)
}

async fn up(dir: &Path, id: &Identity) -> Result<Up> {
    let mut g = grants(false)?;
    g.grant_commands(PlayerId(support::life::P), vec![CommandPerm::Give]);
    // 建造器和电池是工业线的物品。
    let wanted = ["machine", "logistics", "blocks"];
    let all = mw_packs::builtin().manifests().into_iter();
    let packs: Vec<_> = all.filter(|m| wanted.contains(&m.id)).collect();
    let u = start_with(dir, id, g, |cfg| cfg.packs = packs).await?.0;
    join(&u.client).await?;
    Ok(u)
}

async fn join(c: &LiveClient) -> Result<()> {
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let pose = PlayerMove {
        lease: here.lease,
        sequence: 1,
        pose: Some(here.pose),
    };
    c.update_presence(Mode::Tcp, pose).await?;
    Ok(())
}

async fn send(u: &Up, op: u64, cmd: AuthorityCommand) -> Result<()> {
    u.client.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(())
}

fn inv_cmd(kind: u8, slot: u16) -> AuthorityCommand {
    AuthorityCommand::Inv {
        kind,
        slot,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    }
}

async fn give(u: &Up, op: u64, line: &str) -> Result<()> {
    u.client
        .submit_server_command(Mode::Tcp, OpId(op), line)
        .await?;
    Ok(())
}

fn area(corners: [[i32; 3]; 2], sneak: bool) -> AuthorityCommand {
    AuthorityCommand::Area {
        corners: Some(corners),
        sneak,
    }
}

async fn has(u: &Up, key: &str) -> Result<bool> {
    let (_, snap) = u.client.fetch_inventory(Mode::Tcp).await?;
    Ok(snap.data.windows(key.len()).any(|w| w == key.as_bytes()))
}

#[tokio::test]
async fn the_server_fills_from_its_own_inventory_and_undo_survives_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u = up(&dir, &id).await?;
    give(&u, 1, "/give area_builder_l1 1").await?;
    give(&u, 2, "/give cell_t1 1").await?;
    // 一块泥土经光标放进副手指定放什么；料从主背包扣，另给四块。
    give(&u, 3, "/give dirt 1").await?;
    send(&u, 4, inv_cmd(0, 2)).await?;
    send(&u, 5, inv_cmd(4, 0)).await?;
    give(&u, 6, "/give dirt 4").await?;
    send(&u, 7, area(BOX, false)).await?;
    // 四格正好用完主背包的四块：等冷却过了再填旁边一格，已经没料。
    for _ in 0..10 {
        u.auth.tick()?;
    }
    assert!(send(&u, 8, area(NEXT, false)).await.is_err());
    // 一块电池换成空电池，余电留在建造器里。
    assert!(has(&u, "cell_t1_empty").await?);
    // 不存档就崩溃：地形、背包与撤销记录都只靠交接日志找回。
    crash(u).await;
    let u = up(&dir, &id).await?;
    let disk = |at| block_on_disk(&dir, &blocks, at);
    u.auth.save_at_boundary(&dir)?;
    for cell in CELLS {
        assert_eq!(disk(cell)?, "base:dirt", "{cell:?}");
    }
    assert!(has(&u, "cell_t1_empty").await?);
    // 副手收回主背包，空手潜行右键是撤销。
    send(&u, 9, inv_cmd(4, 0)).await?;
    send(&u, 10, inv_cmd(0, 5)).await?;
    send(&u, 11, area(BOX, true)).await?;
    u.auth.save_at_boundary(&dir)?;
    for cell in CELLS {
        assert_eq!(disk(cell)?, "base:air", "{cell:?}");
    }
    // 没有记录可撤时整条拒绝。
    assert!(send(&u, 12, area(BOX, true)).await.is_err());
    u.handle.abort();
    Ok(())
}
