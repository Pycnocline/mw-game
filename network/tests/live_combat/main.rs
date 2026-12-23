//! 服务端战斗：与单机同一份规则、同名同字节的 `combat_state` 域；敌怪经现有生物通道可见；
//! 攻击走新增的 `Attack` 命令，对生命的扣减与单机的宿主结算一致。
#![cfg(feature = "combat")]

mod death;
mod hound;
mod hurt;
mod items;
mod rig;
use anyhow::Result;
use mw_mod_combat::host::{ActorInfo, ActorLookup, CombatHost, Strike, FIST_DAMAGE};
use mw_runtime::ActorPose;
use rig::*;

struct Nobody;
impl ActorLookup for Nobody {
    fn actor(&self, _: u64) -> Option<ActorInfo> {
        None
    }
}

/// 新手保护期内敌怪不索敌；这些测试考察追击与攻击，所以让玩家 7 先出过手，保护已结束。
fn struck_state() -> Vec<u8> {
    let mut host = CombatHost::open(SEED as u64, 0, None, &Nobody).unwrap().0;
    host.player_struck(0, 7);
    host.save()
}

/// 玩家站在出生点，等一只敌怪走到身边。
async fn mob_next_to_player(r: &Rig) -> Result<u64> {
    r.join().await?;
    r.tick(5)?;
    let first = r.mobs().await?;
    assert_eq!(first.len(), 1, "第五秒刷出第一只，经生物通道可见");
    // 刷出的位置离玩家约十格，超出触达：攻击被拒。
    assert!(r.attack(first[0].id).await.is_err());
    r.tick(5)?;
    let near = r.mobs().await?;
    let mob = near.iter().find(|m| m.id == first[0].id).expect("还在");
    let d = |a: i32, b: f64| (f64::from(a) / 1000.0 - b).abs();
    assert!(d(mob.pos_mm[0], 0.5) < 3.0 && d(mob.pos_mm[2], 0.5) < 3.0);
    Ok(mob.id)
}

#[tokio::test]
async fn hostile_mobs_spawn_on_world_time_are_visible_and_chase_the_player() -> Result<()> {
    let r = rig(Some(struck_state()), true).await?;
    r.join().await?;
    r.tick(4)?;
    assert!(r.mobs().await?.is_empty(), "间隔没到不刷");
    r.tick(1)?;
    let mobs = r.mobs().await?;
    assert_eq!(mobs.len(), 1);
    let start = mobs[0].pos_mm;
    r.tick(3)?;
    let later = r.mobs().await?;
    let moved = later.iter().find(|m| m.id == mobs[0].id).unwrap().pos_mm;
    let dist = |p: [i32; 3]| (f64::from(p[0] - 500).powi(2) + f64::from(p[2] - 500).powi(2)).sqrt();
    assert!(dist(moved) < dist(start) - 5_000.0, "三秒走近了至少五米");
    Ok(())
}

#[tokio::test]
async fn attack_command_reduces_health_exactly_like_the_shared_host() -> Result<()> {
    let r = rig(Some(struck_state()), true).await?;
    let id = mob_next_to_player(&r).await?;
    let before = r.combat()?;
    let mob = &before.view().enemies[&id];
    let pose = ActorPose {
        pos_mm: [0; 3],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    // 同样的状态、同样的空手，交给共享宿主结算，作为期望。
    let mut expected = before.fork();
    assert_eq!(expected.strike(10_000, id, &pose, None), Strike::Hit);
    r.attack(id).await?;
    let after = r.combat()?;
    assert_eq!(
        after.view().enemies[&id].fighter.hp,
        expected.view().enemies[&id].fighter.hp
    );
    // 手算：空手一点伤害，再按词缀补一次受击再生，不超过上限。
    let f = &mob.fighter;
    let hand = (f.hp - FIST_DAMAGE + f.regen_per_s).min(f.max_hp);
    assert_eq!(after.view().enemies[&id].fighter.hp, hand);
    Ok(())
}

#[tokio::test]
async fn killing_a_mob_removes_it_counts_the_kill_and_hands_over_bones() -> Result<()> {
    let r = rig(Some(struck_state()), true).await?;
    let id = mob_next_to_player(&r).await?;
    r.give("iron_sword", 1).await?;
    r.select(0).await?;
    let mut swings = 0;
    while r.mobs().await?.iter().any(|m| m.id == id) {
        r.attack(id).await?;
        swings += 1;
        assert!(swings < 30, "铁剑总能在三十下内打倒一只怪");
        r.tick(2)?;
    }
    let (_, count) = r.saved()?;
    assert!(count("bone") >= 1);
    assert_eq!(r.combat()?.view().kills, 1);
    // 已经没了：再打被拒。
    assert!(r.attack(id).await.is_err());
    Ok(())
}

#[tokio::test]
async fn economy_ledger_is_saved_and_a_plain_kill_issues_no_elite_bag() -> Result<()> {
    let r = rig(Some(struck_state()), true).await?;
    let id = mob_next_to_player(&r).await?;
    r.give("iron_sword", 1).await?;
    r.select(0).await?;
    while r.mobs().await?.iter().any(|m| m.id == id) {
        r.attack(id).await?;
        r.tick(2)?;
    }
    // 近基地刷出的是普通怪：击倒不发袋，账本域在，且该怪的签发键还没用过。
    let mut ledger = r.economy()?.expect("计划里有经济包，账本域应已落盘");
    assert_eq!(ledger.elite_kill(1, (id, 7), (1, 0)).unwrap().len(), 1);
    Ok(())
}

#[tokio::test]
async fn single_player_save_opens_and_keeps_its_counters() -> Result<()> {
    // 单机在第 35 秒存下的当前布局，原样交给服务端。
    let sp = CombatHost::open(SEED as u64, 0, None, &Nobody).unwrap().0;
    let bytes = sp.save();
    let r = rig(Some(bytes.clone()), true).await?;
    r.tick(3)?;
    let (after, _) = r.saved()?;
    assert_eq!(after.as_deref(), Some(&bytes[..]), "没有玩家在线，状态不变");
    // 旧布局（只有计数）也能读，落盘后是当前布局。
    let mut w = mw_runtime::Writer::new();
    w.u32(1).u64(7).u64(35_000).u32(0);
    let r = rig(Some(w.finish()), true).await?;
    let host = r.combat()?;
    assert_eq!(
        (host.view().spawn_counter, host.view().last_spawn_ms),
        (7, 35_000)
    );
    assert!(host.view().regen_on_hit);
    Ok(())
}

#[tokio::test]
async fn dormant_combat_domain_survives_a_server_without_the_pack() -> Result<()> {
    let sp = CombatHost::open(SEED as u64, 0, None, &Nobody).unwrap().0;
    let before = sp.save();
    let r = rig(Some(before.clone()), false).await?;
    r.join().await?;
    r.tick(12)?;
    assert!(r.mobs().await?.is_empty(), "计划里没有战斗：不刷怪");
    assert!(r.attack(0).await.is_err(), "也不认攻击命令");
    let (after, _) = r.saved()?;
    assert_eq!(after.as_deref(), Some(&before[..]));
    Ok(())
}
