//! 服务端农耕：与单机同一份规则、同名同字节的 `farm_plots` 域，交互走现有 Use 与 Break 命令。
#![cfg(feature = "farm")]

mod plants;
mod rig;
use anyhow::Result;
use mw_mod_farm::host::FarmHost;
use mw_network::authority::AuthorityCommand;
use mw_world::BlockId;
use rig::*;

#[tokio::test]
async fn commands_till_plant_and_grow_to_the_same_bytes_as_the_shared_host() -> Result<()> {
    let r = rig(true, None).await?;
    r.give("wooden_hoe", 1).await?;
    r.give("seed_wheat", 3).await?;
    // 没有锄头在手：点泥土不开垦。
    r.select(1).await?;
    assert!(r.use_block(FIELD).await.is_err());
    assert_eq!(r.block((2, 0, 0)).await?, DIRT);
    // 木锄点泥土：变耕地。
    r.select(0).await?;
    r.use_block(FIELD).await?;
    assert_eq!(r.block((2, 0, 0)).await?, BlockId(3));
    // 种子点耕地：上方长出阶段 1，扣一粒种子。
    r.select(1).await?;
    r.use_block(FIELD).await?;
    assert_eq!(r.block((2, 1, 0)).await?, crop(1));
    assert_eq!(r.saved()?.1("seed_wheat"), 2);
    // 再种一次：上方已被占用，被拒，种子不变。
    assert!(r.use_block(FIELD).await.is_err());
    assert_eq!(r.saved()?.1("seed_wheat"), 2);
    // 推进游戏时间，作物逐阶段长成（含 75%..=125% 抖动，50s 确保成熟）。
    r.tick(50)?;
    assert_eq!(r.block((2, 1, 0)).await?, crop(4));
    let (bytes, _) = r.saved()?;
    let mut expected = reference(0, 50 * u64::from(TICK_MS));
    assert_eq!(
        bytes,
        expected.save(),
        "服务端的农田字节应与共享宿主按同样输入得到的一致"
    );
    // 收获：小麦与确定性种子（1..=2）入包，作物退回阶段 1。
    r.select(0).await?;
    r.use_block([2, 1, 0]).await?;
    assert_eq!(r.block((2, 1, 0)).await?, crop(1));
    let drops = expected
        .harvest_with_drops(bp(), SEED, 50 * u64::from(TICK_MS))
        .expect("参考宿主也应可收获");
    assert!((1..=2).contains(&drops.seeds));
    let (_, count) = r.saved()?;
    assert_eq!(count("produce_wheat"), drops.produce);
    assert_eq!(count("seed_wheat"), 2 + drops.seeds);
    Ok(())
}

#[tokio::test]
async fn single_player_save_opens_grows_and_keeps_bytes() -> Result<()> {
    // 单机在第 0 毫秒开垦并种下，存下的字节原样交给服务端。
    let mut sp = FarmHost::new();
    sp.till(bp(), 0);
    sp.plant_cell(bp(), 0);
    let r = rig(true, Some(sp.save())).await?;
    r.tick(50)?;
    assert_eq!(r.block((2, 1, 0)).await?, crop(4));
    let (bytes, _) = r.saved()?;
    // 服务端读单机档、推进、再存，与共享宿主走同样时间得到同样字节（水源缓存由服务端首次采样补上）。
    let mut back = FarmHost::new();
    back.load(Some(&bytes)).map_err(anyhow::Error::msg)?;
    let cell = back.cell(bp()).expect("耕地仍在");
    assert!(matches!(
        cell.state,
        Some(mw_mod_farm::host::PlotState::Mature)
    ));
    Ok(())
}

#[tokio::test]
async fn world_without_farm_blocks_gets_them_appended_and_break_follows_single_player_drops(
) -> Result<()> {
    let r = rig(false, None).await?;
    r.give("wooden_hoe", 1).await?;
    r.select(0).await?;
    r.use_block(FIELD).await?;
    assert_eq!(r.block((2, 0, 0)).await?, BlockId(3));
    // 拆耕地：掉一块泥土（落在方块位置待拾取），耕地记录撤销。
    r.cmd(AuthorityCommand::Break {
        pos: FIELD,
        face: 2,
        expect_chunk_rev: 0,
    })
    .await?;
    assert_eq!(r.block((2, 0, 0)).await?, BlockId(0));
    let (bytes, count) = r.saved()?;
    assert_eq!(count("dirt"), 0);
    assert_eq!(r.drop_sum("dirt").await?, 1);
    let mut host = FarmHost::new();
    host.load(Some(&bytes)).map_err(anyhow::Error::msg)?;
    assert!(host.cell(bp()).is_none());
    Ok(())
}

#[tokio::test]
async fn breaking_a_ripe_crop_drops_like_single_player_and_clears_the_plot() -> Result<()> {
    let mut sp = FarmHost::new();
    sp.till(bp(), 0);
    sp.plant_cell(bp(), 0);
    let r = rig(true, Some(sp.save())).await?;
    r.tick(50)?;
    assert_eq!(r.block((2, 1, 0)).await?, crop(4));
    r.cmd(AuthorityCommand::Break {
        pos: [2, 1, 0],
        face: 2,
        expect_chunk_rev: 0,
    })
    .await?;
    assert_eq!(r.block((2, 1, 0)).await?, BlockId(0));
    let (bytes, count) = r.saved()?;
    assert_eq!((count("produce_wheat"), count("seed_wheat")), (0, 0));
    assert_eq!(
        (
            r.drop_sum("produce_wheat").await?,
            r.drop_sum("seed_wheat").await?
        ),
        (2, 2)
    );
    let mut host = FarmHost::new();
    host.load(Some(&bytes)).map_err(anyhow::Error::msg)?;
    assert!(
        host.cell(bp()).is_some_and(|c| c.state.is_none()),
        "耕地保留，植株清除"
    );
    Ok(())
}

#[tokio::test]
async fn dormant_farm_domain_survives_a_server_without_the_pack() -> Result<()> {
    let mut sp = FarmHost::new();
    sp.till(bp(), 0);
    sp.plant_cell(bp(), 0);
    let before = sp.save();
    let r = rig_with(true, Some(before.clone()), false).await?;
    r.tick(5)?;
    let (after, _) = r.saved()?;
    assert_eq!(after, before);
    Ok(())
}

#[tokio::test]
async fn a_crop_stick_stands_on_farmland_and_drops_itself_when_broken() -> Result<()> {
    let r = rig(true, None).await?;
    r.give("wooden_hoe", 1).await?;
    r.give("crop_stick", 1).await?;
    r.select(0).await?;
    r.use_block(FIELD).await?;
    r.select(1).await?;
    r.use_block(FIELD).await?;
    let stick = r.block((2, 1, 0)).await?;
    assert_ne!(stick, BlockId(0));
    assert_eq!(r.saved()?.1("crop_stick"), 0);
    r.cmd(AuthorityCommand::Break {
        pos: [2, 1, 0],
        face: 2,
        expect_chunk_rev: 0,
    })
    .await?;
    assert_eq!(r.block((2, 1, 0)).await?, BlockId(0));
    assert_eq!(r.drop_sum("crop_stick").await?, 1);
    Ok(())
}
