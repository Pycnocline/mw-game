//! 服务端畜牧：与单机同一份规则、同名同字节的 `husbandry_state` 域，交互走现有 Use 与 Break 命令。
#![cfg(feature = "husbandry")]

mod herd;
mod refs;
mod rig;
mod tend;
use anyhow::Result;
use mw_mod_husbandry::host::HusbandryHost;
use refs::*;
use rig::*;

/// 放下饲槽并喂一份饲料，物品栏里留下 2 份饲料。
async fn place_and_feed(r: &Rig) -> Result<()> {
    r.give("trough", 1).await?;
    r.give("fodder", 3).await?;
    r.select(0).await?;
    r.use_block(GROUND).await?;
    assert_eq!(r.block((2, 1, 0)).await?, mw_world::BlockId(2));
    r.select(1).await?;
    r.use_block(TROUGH_AT).await?;
    Ok(())
}

#[tokio::test]
async fn commands_feed_produce_and_collect_to_the_same_bytes_as_the_shared_host() -> Result<()> {
    let (group, ids) = actors(1);
    let r = rig(
        Saved {
            actors: group,
            ..Saved::default()
        },
        false,
    )
    .await?;
    place_and_feed(&r).await?;
    assert_eq!(r.saved()?.2("fodder"), 2, "喂一份扣一份");
    r.tick(40)?;
    let (bytes, _, _) = r.saved()?;
    assert_eq!(
        bytes,
        reference(ids.clone(), 40 * u64::from(TICK_MS)).save(),
        "服务端的牧场字节应与共享宿主按同样输入得到的一致"
    );
    // 空手点饲槽：只有一头牛不能繁殖，暂存的牛奶入包。
    r.select(5).await?;
    r.use_block(TROUGH_AT).await?;
    let (bytes, _, count) = r.saved()?;
    assert!(count("milk") >= 1);
    let mut expect = reference(ids, 40 * u64::from(TICK_MS));
    let taken = expect.use_idle(pen_pos(), 40 * u64::from(TICK_MS));
    assert_eq!(bytes, expect.save());
    let mw_mod_husbandry::host::TroughUse::Took(items) = taken else {
        panic!("共享宿主也应取到产出");
    };
    assert_eq!(items[0].1, count("milk"));
    // 再点一次没有可做的事，被拒，状态不变。
    assert!(r.use_block(TROUGH_AT).await.is_err());
    assert_eq!(r.saved()?.0, bytes);
    Ok(())
}

#[tokio::test]
async fn breeding_spawns_the_calf_through_the_actor_host() -> Result<()> {
    let (group, _) = actors(2);
    let r = rig(
        Saved {
            actors: group,
            ..Saved::default()
        },
        true,
    )
    .await?;
    place_and_feed(&r).await?;
    // 再喂一份凑够一对牛繁殖要用的饲料；两头牛都绑定到畜栏后，空手点饲槽开始繁殖。
    r.use_block(TROUGH_AT).await?;
    r.tick(2)?;
    r.select(5).await?;
    r.use_block(TROUGH_AT).await?;
    let (_, before, _) = r.saved()?;
    assert_eq!(before, 2);
    r.tick(20)?;
    let (bytes, alive, _) = r.saved()?;
    assert_eq!(alive, 3, "怀孕期满后出生一头新生物");
    let mut host = HusbandryHost::new();
    host.load(Some(&bytes), None).map_err(anyhow::Error::msg)?;
    assert_eq!(host.pasture().pen(pen_pos()).unwrap().actors.len(), 3);
    Ok(())
}

#[tokio::test]
async fn single_player_save_opens_binds_and_advances_to_the_same_bytes() -> Result<()> {
    // 单机在第 0 毫秒喂料，牛已经绑定到畜栏；存下的域与生物字节原样交给服务端。
    let (group, ids) = actors(1);
    let mut sp = HusbandryHost::new();
    let mut fake = Fake {
        strays: ids.clone(),
        born: Vec::new(),
    };
    sp.feed(pen_pos(), 0, &mut fake);
    advance(&mut sp, &mut fake, 0, 1_000, true);
    let r = rig(
        Saved {
            domain: Some(sp.save()),
            actors: group,
        },
        true,
    )
    .await?;
    // 客户端连上后区块装入，停放的乳牛随之唤醒。
    r.block((0, 0, 0)).await?;
    assert_eq!(r.saved()?.1, 1);
    r.tick(40)?;
    let (bytes, _, _) = r.saved()?;
    advance(&mut sp, &mut fake, 1_000, 40_000, false);
    // 服务端从第 0 刻起每刻推进，共享宿主走同样的时间：字节一致。
    let mut expect = HusbandryHost::new();
    expect
        .load(Some(&sp.save()), None)
        .map_err(anyhow::Error::msg)?;
    assert_eq!(bytes.len(), expect.save().len());
    let mut got = HusbandryHost::new();
    got.load(Some(&bytes), None).map_err(anyhow::Error::msg)?;
    let produced = |h: &HusbandryHost| h.pasture().pen(pen_pos()).unwrap().produced.clone();
    assert!(produced(&got).get("milk").copied().unwrap_or(0) >= 1);
    assert_eq!(produced(&got), produced(&expect));
    Ok(())
}

#[tokio::test]
async fn breaking_the_trough_drops_it_and_removes_the_pen() -> Result<()> {
    let r = rig(Saved::default(), false).await?;
    place_and_feed(&r).await?;
    r.break_block(TROUGH_AT).await?;
    assert_eq!(r.block((2, 1, 0)).await?, mw_world::BlockId(0));
    let (bytes, _, count) = r.saved()?;
    assert_eq!(count("trough"), 0);
    assert_eq!(r.drop_sum("trough").await?, 1);
    let mut host = HusbandryHost::new();
    host.load(Some(&bytes), None).map_err(anyhow::Error::msg)?;
    assert!(host.is_empty());
    Ok(())
}

#[tokio::test]
async fn dormant_husbandry_domain_survives_a_server_without_the_pack() -> Result<()> {
    let (group, ids) = actors(1);
    let mut sp = HusbandryHost::new();
    let mut fake = Fake {
        strays: ids,
        born: Vec::new(),
    };
    sp.feed(pen_pos(), 0, &mut fake);
    let before = sp.save();
    let r = rig_with(
        Saved {
            domain: Some(before.clone()),
            actors: group,
        },
        true,
        false,
    )
    .await?;
    r.tick(5)?;
    let (after, _, _) = r.saved()?;
    assert_eq!(after, before);
    Ok(())
}

#[tokio::test]
async fn hunting_a_wild_animal_gives_raw_meat_and_removes_it() -> Result<()> {
    let (group, ids) = actors_at(1, [1_500, 1_000, 500]);
    let r = rig(
        Saved {
            actors: group,
            ..Saved::default()
        },
        false,
    )
    .await?;
    let attack = mw_network::authority::AuthorityCommand::Attack { actor_id: ids[0] };
    r.cmd(attack.clone()).await?;
    let (_, alive, count) = r.saved()?;
    assert_eq!((alive, count("raw_meat")), (0, 2));
    assert!(r.cmd(attack).await.is_err());
    Ok(())
}
