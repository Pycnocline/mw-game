//! 联机掉落物双客户端并发拾取、部分拾取、冷却校验、不可表示物品拒绝与崩溃重放测试。
//!
//! 守恒基线：甲携带 7 件可丢物品，抛出 3 件（背包 4、地面 3）。
//! 冷却到期后双客户端并发竞争这 3 件（完整容纳与仅能容纳 1 件两种用例），合计始终为 7。

mod rig;

use anyhow::Result;
use mw_network::{authority::AuthorityCommand, identity::Identity, Mode};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_session::OpId;
use rig::{crash, ground_piles, inv_count, items, make_save, seed_player, start};

#[tokio::test]
async fn concurrent_two_client_pickup_conserves_seven_and_replays_once() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let (blocks, _) = make_save(&dir)?;
    seed_player(&dir, &blocks, 7, "berry", 7, None)?;
    seed_player(&dir, &blocks, 8, "berry", 0, None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    let rig = start(&dir, &id).await?;
    // 朝 +Z 斜向下掷到出生块石地上（避免朝 -Z 掷出已加载区块掉入虚空）。
    let throw = AuthorityCommand::Throw {
        from: 0,
        count: 3,
        aim: mw_actions::encode_aim(std::f32::consts::PI, -1.0),
    };
    let (_, thrown_rcpt) = rig.a.submit_command(Mode::Tcp, OpId(1), &throw).await?;
    assert_eq!(inv_count(&rig.a, "berry").await?, 4);
    let piles = ground_piles(&rig.b, &blocks, 900).await?;
    assert_eq!(piles.len(), 1);
    let (pile_id, pile_count) = piles[0];
    assert_eq!(pile_count, 3);

    // 抛后崩溃未存档：重放后仍只有 1 堆 3 件、背包 4 件，原操作号返回原回执。
    crash(rig).await;
    let rig = start(&dir, &id).await?;
    assert_eq!(
        rig.a.submit_command(Mode::Tcp, OpId(1), &throw).await?.1,
        thrown_rcpt
    );
    assert_eq!(inv_count(&rig.a, "berry").await?, 4);
    assert_eq!(
        ground_piles(&rig.b, &blocks, 901).await?,
        vec![(pile_id, 3)]
    );

    // 冷却结束前不能拾取。
    let take = AuthorityCommand::Pickup {
        drop_id: pile_id,
        expect_drop_rev: 0,
    };
    assert!(rig
        .b
        .submit_command(Mode::Tcp, OpId(1), &take)
        .await
        .is_err());

    // 推进游戏世界时钟越过抛掷冷却（1.6s），再令两人同时竞争这 3 件。
    for _ in 0..40 {
        rig.auth.tick()?;
    }
    let (ra, rb) = tokio::join!(
        rig.a.submit_command(Mode::Tcp, OpId(2), &take),
        rig.b.submit_command(Mode::Tcp, OpId(2), &take),
    );
    let wins = usize::from(ra.is_ok()) + usize::from(rb.is_ok());
    assert_eq!(wins, 1, "only one concurrent pickup may succeed");
    let a_cnt = inv_count(&rig.a, "berry").await?;
    let b_cnt = inv_count(&rig.b, "berry").await?;
    let g_cnt: u32 = ground_piles(&rig.a, &blocks, 902)
        .await?
        .iter()
        .map(|(_, c)| c)
        .sum();
    assert_eq!(a_cnt + b_cnt + g_cnt, 7, "conservation total must stay 7");
    assert_eq!(g_cnt, 0);

    // 拾取提交后尚未存档崩溃：重启重放不会复活已取走的物品。
    let (winner_is_a, win_rcpt) = if let Ok((_, r)) = ra {
        (true, r)
    } else {
        (false, rb.unwrap().1)
    };
    crash(rig).await;
    let rig = start(&dir, &id).await?;
    assert_eq!(ground_piles(&rig.a, &blocks, 903).await?.len(), 0);
    let retry = if winner_is_a {
        rig.a.submit_command(Mode::Tcp, OpId(2), &take).await?.1
    } else {
        rig.b.submit_command(Mode::Tcp, OpId(2), &take).await?.1
    };
    assert_eq!(retry, win_rcpt);
    assert_eq!(
        inv_count(&rig.a, "berry").await? + inv_count(&rig.b, "berry").await?,
        7
    );
    rig.handle.abort();
    Ok(())
}

#[tokio::test]
async fn partial_one_item_pickup_conserves_total_and_leaves_two() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let (blocks, _) = make_save(&dir)?;
    seed_player(&dir, &blocks, 7, "berry", 7, None)?;
    seed_player(&dir, &blocks, 8, "berry", 0, Some(1))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let rig = start(&dir, &id).await?;
    let cap = items().max_stack(items().id("berry").unwrap());
    let b_before = inv_count(&rig.b, "berry").await?;
    assert_eq!(b_before, cap - 1);
    let throw = AuthorityCommand::Throw {
        from: 0,
        count: 3,
        aim: mw_actions::encode_aim(std::f32::consts::PI, -1.0),
    };
    rig.a.submit_command(Mode::Tcp, OpId(1), &throw).await?;
    let pile_id = ground_piles(&rig.b, &blocks, 910).await?[0].0;
    for _ in 0..40 {
        rig.auth.tick()?;
    }
    let take = AuthorityCommand::Pickup {
        drop_id: pile_id,
        expect_drop_rev: 0,
    };
    rig.b.submit_command(Mode::Tcp, OpId(1), &take).await?;
    let a_after = inv_count(&rig.a, "berry").await?;
    let b_after = inv_count(&rig.b, "berry").await?;
    let g_after: u32 = ground_piles(&rig.a, &blocks, 911)
        .await?
        .iter()
        .map(|(_, c)| c)
        .sum();
    assert_eq!((a_after, b_after - b_before, g_after), (4, 1, 2));
    rig.handle.abort();
    Ok(())
}

#[tokio::test]
async fn unrepresentable_item_throw_is_rejected_without_losing_metadata() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let (blocks, _) = make_save(&dir)?;
    // `log` 不在世界物品表 `base:berry,base:stone` 里，丢出必须拒绝且留在背包。
    seed_player(&dir, &blocks, 7, "log", 5, None)?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let rig = start(&dir, &id).await?;
    let throw = AuthorityCommand::Throw {
        from: 0,
        count: 1,
        aim: mw_actions::encode_aim(0.0, 0.0),
    };
    assert!(rig
        .a
        .submit_command(Mode::Tcp, OpId(1), &throw)
        .await
        .is_err());
    assert_eq!(inv_count(&rig.a, "log").await?, 5);
    assert!(ground_piles(&rig.a, &blocks, 920).await?.is_empty());
    rig.handle.abort();
    Ok(())
}

#[test]
fn drop_command_replay_smoke_does_not_touch_raw_world_clock() {
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let mut world = modules.build(WorldConfig::default()).unwrap();
    world
        .submit(RawCmd {
            target: mw_mod_drops::DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: b"spawn 0 5000 0 0 0 0 0 2 0".to_vec(),
        })
        .unwrap();
    let before = world.now_ms();
    mw_mod_drops::DropsSystem::replay_physics_tick(&mut world, 0, 50).unwrap();
    assert_eq!(world.now_ms(), before);
}
