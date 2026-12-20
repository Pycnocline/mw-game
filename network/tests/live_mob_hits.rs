//! 敌怪命中进玩家体征的整条链路：真实刷出的敌怪追上玩家、命中扣血，崩溃后重放日志与不崩溃一致。
//! 同一存档与种子下模拟只依赖游戏时间，所以“跑 N 刻后存盘”与“跑 N 刻后崩溃、重启重放、再存盘”
//! 读到的生命必须相同；并且敌怪确实扣了血。
#![cfg(feature = "combat")]

use anyhow::Result;
use mw_network::authority::{hash_ticket, AuthorityGrants, PlayerMove};
use mw_network::identity::Identity;
use mw_network::Mode;
use mw_session::PlayerId;
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::combat as rig;
use support::death::{crash, Up};
use support::life::{find, health_on_disk, start_with, A};

fn grants() -> Result<AuthorityGrants> {
    let mut g = AuthorityGrants::new();
    for pos in rig::chunks() {
        g.grant(hash_ticket(&A), PlayerId(7), 1, pos)?;
    }
    Ok(g)
}

async fn up(dir: &Path, id: &Identity) -> Result<Up> {
    let tune = |c: &mut mw_network::authority::AuthorityConfig| {
        c.tick_ms = rig::TICK_MS;
        c.packs = vec![mw_pack_host::COMBAT_MANIFEST];
    };
    Ok(start_with(dir, id, grants()?, tune).await?.0)
}

/// 玩家入场并报到出生点，之后才算在线。
async fn join(u: &Up) -> Result<()> {
    let (_, spawn) = u
        .client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let first = PlayerMove {
        lease: spawn.lease,
        sequence: 1,
        pose: Some(spawn.pose),
    };
    u.client.update_presence(Mode::Tcp, first).await?;
    find(&u.client, "berry").await?;
    Ok(())
}

#[tokio::test]
async fn mob_hits_cost_health_and_a_crash_replays_to_the_same_health() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    // 第五秒刷出，约十格外追来，第十秒前后到身边并开始每秒一击；十四秒时已被打中数次、仍活着。
    const TICKS: u32 = 14;
    let mut seen = Vec::new();
    for crashing in [false, true] {
        let dir = home.path().join(format!("save{crashing}"));
        let blocks = rig::make_save(&dir)?;
        let u = up(&dir, &id).await?;
        join(&u).await?;
        (0..TICKS).try_for_each(|_| u.auth.tick())?;
        let u = if crashing {
            crash(u).await;
            up(&dir, &id).await?
        } else {
            u
        };
        u.auth.save_at_boundary(&dir)?;
        seen.push(health_on_disk(&dir, &blocks)?);
        u.handle.abort();
    }
    assert!(seen[0] < 20, "敌怪命中扣了血：{seen:?}");
    assert_eq!(seen[0], seen[1], "崩溃重放后生命相同：{seen:?}");
    Ok(())
}
