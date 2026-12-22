//! 联机装信号芯片：框选封装与拷贝由服务端裁决，装好后立刻崩溃也不丢。

use anyhow::{anyhow, Result};
use mw_circuit::{ChipSource, Piece};
use mw_network::authority::{AuthorityCommand, CommandPerm, CommandReceipt};
use mw_network::{identity::Identity, Mode};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::{crash, Up};
use support::life::{block_on_disk, grants, start_with, P};

/// 一条反相电路，两头是引脚，信号向东走：没有输入时输出是亮的。
const BOX: ([i32; 3], [i32; 3]) = ([1, 1, 4], [3, 1, 4]);
const FIRST: [i32; 3] = [2, 1, 2];
const SECOND: [i32; 3] = [2, 3, 2];
const FAR: [i32; 3] = [14, 1, 14];

fn lamp(chip: [i32; 3]) -> [i32; 3] {
    [chip[0] + 1, chip[1], chip[2]]
}

fn make_save(dir: &Path) -> Result<Registry> {
    let mut blocks = Registry::new();
    let names = Piece::all().map(Piece::name);
    for n in ["base:stone".to_owned()].into_iter().chain(names) {
        blocks
            .register(BlockDef::solid(&n, 1))
            .map_err(|e| anyhow!(e))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |[x, y, z]: [i32; 3], name: &str| {
        let at = LocalPos::new(x as u8, y as u8, z as u8);
        chunk.set(at, blocks.lookup(name).expect("named"));
    };
    for i in 0..256 {
        put([i % 16, 0, i / 16], "base:stone");
    }
    put(BOX.0, "base:signal_pin:west");
    put([2, 1, 4], "base:signal_inverter:west");
    put(BOX.1, "base:signal_pin:west");
    for chip in [FIRST, SECOND, FAR] {
        put(chip, "base:signal_chip");
        put(lamp(chip), "base:signal_lamp");
    }
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    store.flush()?;
    Ok(blocks)
}

async fn fill(u: &Up, op: u64, pos: [i32; 3], from: ChipSource) -> Result<CommandReceipt> {
    let cmd = AuthorityCommand::Chip { pos, from };
    let sent = u.client.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(sent.1)
}

/// 推进一阵，看 `chip` 和它的灯。
fn looks(u: &Up, dir: &Path, blocks: &Registry, chip: [i32; 3]) -> Result<[String; 2]> {
    for _ in 0..40 {
        u.auth.tick()?;
    }
    u.auth.save_at_boundary(dir)?;
    Ok([
        block_on_disk(dir, blocks, chip)?,
        block_on_disk(dir, blocks, lamp(chip))?,
    ])
}

#[tokio::test]
async fn chips_are_filled_by_the_server_and_survive_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = || async { anyhow::Ok(start_with(&dir, &id, grants(false)?, |_| ()).await?.0) };
    let u = up().await?;
    let area = ChipSource::Area(BOX.1, BOX.0);
    let blank = ["base:signal_chip", "base:signal_lamp"];
    let done = ["base:signal_chip_on", "base:signal_lamp_on"];

    // 够不着的芯片、不是芯片的格、没有引脚的框、看不见的来源、空白的来源都装不成。
    assert!(fill(&u, 1, FAR, area).await.is_err());
    assert!(fill(&u, 2, BOX.0, area).await.is_err());
    let bare = ChipSource::Area([2, 1, 4], [2, 1, 4]);
    assert!(fill(&u, 3, FIRST, bare).await.is_err());
    let hidden = ChipSource::Area(BOX.0, [20, 1, 4]);
    assert!(fill(&u, 4, FIRST, hidden).await.is_err());
    let empty = ChipSource::Copy(SECOND);
    assert!(fill(&u, 5, FIRST, empty).await.is_err());
    assert_eq!(looks(&u, &dir, &blocks, FIRST)?, blank);

    // 装好就崩溃，重启后内容还在，同号重试回原回执。
    let made = fill(&u, 6, FIRST, area).await?;
    crash(u).await;
    let u = up().await?;
    assert_eq!(looks(&u, &dir, &blocks, FIRST)?, done);
    assert_eq!(fill(&u, 6, FIRST, area).await?, made);

    // 拷贝也一样；这次先存盘再重启。
    fill(&u, 7, SECOND, ChipSource::Copy(FIRST)).await?;
    assert_eq!(looks(&u, &dir, &blocks, SECOND)?, done);
    crash(u).await;
    let u = up().await?;
    assert_eq!(looks(&u, &dir, &blocks, SECOND)?, done);
    u.handle.abort();
    Ok(())
}

/// 内容在不在以方块为准：换成空白芯片后，无论直接盖上还是先拆，崩溃重启都不会把旧内容带回来。
#[tokio::test]
async fn a_blank_chip_stays_blank_after_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = || async {
        let mut g = grants(false)?;
        g.grant_commands(PlayerId(P), vec![CommandPerm::SetBlock]);
        anyhow::Ok(start_with(&dir, &id, g, |_| ()).await?.0)
    };
    let u = up().await?;
    let area = ChipSource::Area(BOX.0, BOX.1);
    fill(&u, 1, FIRST, area).await?;
    fill(&u, 2, SECOND, area).await?;
    let done = ["base:signal_chip_on", "base:signal_lamp_on"];
    assert_eq!(looks(&u, &dir, &blocks, FIRST)?, done);
    assert_eq!(looks(&u, &dir, &blocks, SECOND)?, done);
    let lines = [
        "/setblock 2 1 2 base:signal_chip",
        "/setblock 2 3 2 base:air",
        "/setblock 2 3 2 base:signal_chip",
    ];
    for (op, line) in (3..).zip(lines) {
        u.client
            .submit_server_command(Mode::Tcp, OpId(op), line)
            .await?;
    }
    crash(u).await;
    let u = up().await?;
    let blank = ["base:signal_chip", "base:signal_lamp"];
    assert_eq!(looks(&u, &dir, &blocks, FIRST)?, blank);
    assert_eq!(looks(&u, &dir, &blocks, SECOND)?, blank);
    u.handle.abort();
    Ok(())
}
