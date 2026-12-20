//! 遗物箱落点：有编辑权的脚下邻域、无权时向外找最近的有权空格、找不到或没有箱子方块时散落成掉落物。
//! 玩家 7 站在平地上，`(0,0,0)` 区块可编辑，`(1,0,0)` 区块只读。期望的落点按规则手推。

use anyhow::Result;
use mw_network::{identity::Identity, Mode};
use mw_session::OpId;

#[allow(dead_code)]
mod support;
use support::chests::{held as boxed, stored};
use support::death::{flat_grants, flat_world, held, stand_at, start};

const A: [u8; 32] = [43; 32];
const READ_ONLY: mw_world::ChunkPos = mw_world::ChunkPos::new(1, 0, 0);

async fn world_up(
    chest: bool,
) -> Result<(
    tempfile::TempDir,
    std::path::PathBuf,
    mw_world::Registry,
    support::death::Up,
)> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = flat_world(&dir, chest)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let grants = flat_grants(A, home.path())?;
    let up = start(&dir, &id, grants, A).await?;
    Ok((home, dir, blocks, up))
}

#[tokio::test]
async fn a_writable_spot_in_the_neighbourhood_gets_the_chest_in_the_planner_order() -> Result<()> {
    let (_home, dir, blocks, up) = world_up(true).await?;
    let c = &up.client;
    support::give(c, 1, "cobble", 10).await?;
    stand_at(c, 2, [8.5, 1.0, 8.5]).await?;
    // 脚下格 (8,1,8)，全部邻域都在 (0,0,0) 区块、均为空气：规划顺序 i=0 即 (-1,0,-1) → (7,1,7)。
    let r = c
        .submit_server_command(Mode::Tcp, OpId(3), "/kill")
        .await?
        .1;
    assert_eq!(r.message, "killed, death 1 relic 7 1 7 moved 10");
    assert_eq!(held(c, "cobble").await?, 0);
    up.auth.save_at_boundary(&dir)?;
    assert_eq!(
        boxed(&stored(&dir, &blocks)?, [7, 1, 7], "cobble"),
        Some(10)
    );
    Ok(())
}

#[tokio::test]
async fn without_edit_rights_nearby_the_nearest_writable_cell_outside_the_neighbourhood_is_used(
) -> Result<()> {
    let (_home, dir, blocks, up) = world_up(true).await?;
    let c = &up.client;
    support::give(c, 1, "cobble", 10).await?;
    support::give(c, 2, "stone", 2).await?;
    // 站在只读区块里 (17,1,8)：邻域 x=16..18 全在只读区块，一格都不能放。
    // 第二层中离身体中心 (17,2,8) 最近的是距离 2 的轴向格：(17,0,8) 是石头，
    // (17,2,6) 与 (19,2,8) 等在只读区块，(15,2,8) 在可编辑区块且为空气，故落在那里。
    stand_at(c, 3, [17.5, 1.0, 8.5]).await?;
    let r = c
        .submit_server_command(Mode::Tcp, OpId(4), "/kill")
        .await?
        .1;
    assert_eq!(r.message, "killed, death 1 relic 15 2 8 moved 12");
    assert_eq!(r.chunk, Some(mw_world::ChunkPos::new(0, 0, 0)));
    assert_eq!((held(c, "cobble").await?, held(c, "stone").await?), (0, 0));
    up.auth.save_at_boundary(&dir)?;
    let all = stored(&dir, &blocks)?;
    assert_eq!(boxed(&all, [15, 2, 8], "cobble"), Some(10));
    assert_eq!(boxed(&all, [15, 2, 8], "stone"), Some(2));
    Ok(())
}

async fn drops_in(
    c: &mw_network::authority::LiveClient,
    blocks: &mw_world::Registry,
    op: u64,
) -> Result<Vec<(String, u32)>> {
    let (_, _, view) = c
        .fetch_scene(Mode::Tcp, OpId(op), READ_ONLY, None, blocks, None)
        .await?;
    let mut all: Vec<_> = view.drops().map(|d| (d.item, d.count)).collect();
    all.sort();
    Ok(all)
}

#[tokio::test]
async fn with_no_writable_cell_within_reach_the_items_scatter_where_the_player_stands() -> Result<()>
{
    let (_home, _dir, blocks, up) = world_up(true).await?;
    let c = &up.client;
    support::give(c, 1, "cobble", 70).await?;
    support::give(c, 2, "stone", 3).await?;
    // (24,1,8)：向外四层仍然是 x≥20，全在只读区块，没有任何合格的格子。
    stand_at(c, 3, [24.5, 1.0, 8.5]).await?;
    let before = drops_in(c, &blocks, 900).await?;
    let r = c
        .submit_server_command(Mode::Tcp, OpId(4), "/kill")
        .await?
        .1;
    assert_eq!(r.message, "killed, death 1 relic none moved 0");
    assert_eq!(r.chunk, None);
    assert_eq!((held(c, "cobble").await?, held(c, "stone").await?), (0, 0));
    // 70 个圆石按堆叠上限 64 拆成两堆，3 块石头一堆；件数守恒。
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let after = drops_in(c, &blocks, 901).await?;
    let new: Vec<_> = after
        .iter()
        .filter(|d| !before.contains(d))
        .cloned()
        .collect();
    let total = |item: &str| new.iter().filter(|d| d.0 == item).map(|d| d.1).sum::<u32>();
    assert_eq!(
        (total("base:cobble"), total("base:stone")),
        (70, 3),
        "{new:?}"
    );
    assert_eq!(new.len(), 3, "{new:?}");
    let n = c.fetch_death(Mode::Quic, 0).await?.1;
    assert_eq!((n.seq, n.relic, n.moved), (1, None, 0));
    Ok(())
}

#[tokio::test]
async fn a_world_without_a_chest_block_scatters_instead_of_keeping_the_items() -> Result<()> {
    let (_home, _dir, blocks, up) = world_up(false).await?;
    let c = &up.client;
    support::give(c, 1, "stone", 5).await?;
    stand_at(c, 2, [8.5, 1.0, 8.5]).await?;
    let r = c
        .submit_server_command(Mode::Tcp, OpId(3), "/kill")
        .await?
        .1;
    assert_eq!(r.message, "killed, death 1 relic none moved 0");
    assert_eq!(held(c, "stone").await?, 0);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let (_, _, view) = c
        .fetch_scene(
            Mode::Tcp,
            OpId(900),
            mw_world::ChunkPos::new(0, 0, 0),
            None,
            &blocks,
            None,
        )
        .await?;
    let stone: u32 = view
        .drops()
        .filter(|d| d.item == "base:stone")
        .map(|d| d.count)
        .sum();
    assert_eq!(stone, 5);
    Ok(())
}
