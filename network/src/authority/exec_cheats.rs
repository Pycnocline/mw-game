//! 创造、调试与回家指令的执行。语法和回执格式在 `mw-cheats`，这里只改权威状态。
//!
//! 改背包、体征和模式的指令走交接日志；家与路标跟 `/waypoint` 一样随存档批次写出。
//! 飞行、速度和连锁速度只在内存里，重新进服后归零。

use super::handoff::Ledger;
use super::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use anyhow::{anyhow, ensure, Context, Result};
use mw_cheats::{Cheat, Done, GameMode, Motion, RingCmd};
use mw_mod_player::{Mode, Op};
use mw_mod_vitals::Intent as VitalsIntent;
use mw_runtime::action::{Domain, Stage};
use mw_session::{Digest, OpId, PlayerId};

type Who = (PlayerId, OpId, u64, Digest);

pub(super) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    who: Who,
    cheat: Cheat,
) -> Result<ServerCommandReceipt> {
    st.ensure_player(player, ticket, st.started.elapsed().as_millis() as u64)?;
    let done = Done::Applied(cheat);
    match cheat {
        Cheat::Gamemode(m) => {
            let mode = match m {
                GameMode::Survival => Mode::Survival,
                GameMode::Creative => Mode::Creative,
            };
            if m == GameMode::Survival {
                st.presence.3.entry(player).or_default().fly = false;
            }
            player_op(st, who, Op::SwitchMode(mode), &done)
        }
        Cheat::Clear => player_op(st, who, Op::Clear, &done),
        Cheat::Spawnpoint => {
            let pos = feet(st, player)?.map(f64::from);
            player_op(st, who, Op::BindRespawn { pos, bed: None }, &done)
        }
        Cheat::Heal(n) => heal(st, who, n),
        Cheat::Fly(on) => {
            let on = on.context("usage: /fly <on|off>")?;
            st.presence.3.entry(player).or_default().fly = on;
            Ok(reply(&done))
        }
        Cheat::Speed(speed) => {
            st.presence.3.entry(player).or_default().speed = speed;
            Ok(reply(&done))
        }
        // 重力手感只改客户端的运动，服务端只管许可。
        Cheat::Gravity(old) => {
            ensure!(old.is_some(), "usage: /gravity <20|32>");
            Ok(reply(&done))
        }
        Cheat::TntSpeed(n) => {
            st.set_blast_speed(n);
            Ok(reply(&done))
        }
        Cheat::Spawn => {
            let at = super::spawn::find_spawn(st, ticket)?;
            let feet = [at.x as f32 + 0.5, at.y as f32, at.z as f32 + 0.5];
            teleport(st, player, ticket, feet, &done)
        }
        Cheat::SetHome => {
            set_home(st, player)?;
            Ok(reply(&done))
        }
        Cheat::Home => {
            let [x, y, z] = home(st, player).context("no home yet, use /sethome")?;
            let feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
            teleport(st, player, ticket, feet, &done)
        }
        Cheat::Cheats(want) => {
            let (host, on) = st.grants.host().context("only the host can use /cheats")?;
            ensure!(host == player, "only the host can use /cheats");
            let on = want.unwrap_or(!on);
            st.grants.set_host(player, on);
            if !on {
                st.presence.3.insert(player, Motion::default());
            }
            Ok(reply(&Done::Applied(Cheat::Cheats(Some(on)))))
        }
        Cheat::Vehicle(kind) => {
            let at = feet(st, player)?.map(|v| v.floor() as i32);
            let receipt = reply(&done);
            st.stock_vehicle(((who.0, who.1, who.3), &receipt.encode()?), kind, at)?;
            Ok(receipt)
        }
        Cheat::Ring(RingCmd::Build) => {
            let at = feet(st, player)?.map(f64::from);
            let receipt = reply(&done);
            st.stock_ring(((who.0, who.1, who.3), &receipt.encode()?), at)?;
            Ok(receipt)
        }
        Cheat::Ring(RingCmd::Clear) => {
            let count = st.decks.garden_rings().len() as u32;
            let receipt = reply(&Done::RingCleared(count));
            st.clear_garden_rings(((who.0, who.1, who.3), &receipt.encode()?))?;
            Ok(receipt)
        }
        Cheat::Seed => {
            let (seed, version, preset) = st.world_info.clone();
            Ok(reply(&Done::Seed {
                seed,
                version,
                preset,
            }))
        }
        Cheat::Diet => {
            let view = st.diets.view(player.0, st.creative(player));
            let d = view.get(player.0).context("no diet record")?;
            Ok(reply(&Done::Diet(super::diet::summary(d))))
        }
    }
}

/// `/tp <路标名>`。
pub(super) fn to_waypoint(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    name: &str,
) -> Result<ServerCommandReceipt> {
    let dim = st.dims.current(player).dim.as_str().to_owned();
    let w = st.waypoints.as_ref().context("waypoints are not enabled")?;
    let [x, y, z] = w.named(player.0, &dim, name).context("no such waypoint")?;
    let feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
    ensure!(
        st.teleport_player(player, ticket, feet),
        "unsafe or unauthorized destination"
    );
    Ok(message(format!("teleported to {name}")))
}

fn message(text: String) -> ServerCommandReceipt {
    ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message: text,
    }
}

fn reply(done: &Done) -> ServerCommandReceipt {
    message(done.line())
}

fn feet(st: &AuthorityState, player: PlayerId) -> Result<[f32; 3]> {
    st.player_position(player).context("position unknown")
}

fn teleport(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    feet: [f32; 3],
    done: &Done,
) -> Result<ServerCommandReceipt> {
    ensure!(
        st.teleport_player(player, ticket, feet),
        "unsafe or unauthorized destination"
    );
    Ok(reply(done))
}

/// 一步背包域操作：先落日志再提交。
fn player_op(
    st: &mut AuthorityState,
    who: Who,
    op: Op,
    done: &Done,
) -> Result<ServerCommandReceipt> {
    let player = who.0;
    let stage = st.players.plan(player, op, None)?;
    let receipt = reply(done);
    let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    if !parts.is_empty() {
        let none = mw_journal::Handoff::None;
        st.log_parts(Ledger::Server, who, none, parts, &receipt.encode()?)?;
        let now = st.world.now_ms();
        st.players.commit_player(player, stage, now);
    }
    Ok(receipt)
}

fn heal(st: &mut AuthorityState, who: Who, n: Option<u32>) -> Result<ServerCommandReceipt> {
    let player = who.0;
    let rec = *st.vitals.rec(player.0).context("vitals missing")?;
    ensure!(!rec.is_dead(), "player already dead");
    let intent = VitalsIntent {
        player: player.0,
        expect_rev: None,
        op: mw_mod_vitals::Op::Heal {
            amount: n.unwrap_or(u32::MAX),
        },
    };
    let checked = mw_mod_vitals::VitalsDomain::check(&st.vitals.state, &intent)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let mut stage = mw_mod_vitals::VitalsStage::default();
    mw_mod_vitals::VitalsDomain::apply(&st.vitals.state, &mut stage, &checked.plan)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let now = st.world.now_ms();
    let mut after = st.vitals.state.clone();
    mw_mod_vitals::commit(&mut after, stage.clone(), now);
    let healed = after
        .rec(player.0)
        .map_or(0, |r| r.health().saturating_sub(rec.health()));
    // 本来就是满的：没有变化，不写日志。
    let receipt = reply(&Done::Applied(Cheat::Heal(Some(healed))));
    if healed > 0 && !stage.is_empty() {
        let part = st.vitals.part(player.0, &stage, None);
        let none = mw_journal::Handoff::None;
        st.log_parts(Ledger::Server, who, none, vec![part], &receipt.encode()?)?;
        st.vitals.commit(player.0, stage, None, now);
    }
    Ok(receipt)
}

/// 主世界在有领地包时记进领地域（与单机一致），其余维度记进路标域。
fn set_home(st: &mut AuthorityState, player: PlayerId) -> Result<()> {
    let [x, y, z] = feet(st, player)?.map(|v| v.floor() as i32);
    let dim = st.dims.current(player).dim.clone();
    if dim.is_main() {
        let now = st.world.now_ms();
        if let Some(claims) = st.claims.as_mut() {
            return claims.set_home(player, now, [x, y, z]);
        }
    }
    let w = st.waypoints.as_mut().context("waypoints are not enabled")?;
    w.set_home(player.0, dim.as_str(), [x, y, z])
}

fn home(st: &AuthorityState, player: PlayerId) -> Option<[i32; 3]> {
    let dim = st.dims.current(player).dim.clone();
    match st.claims.as_ref().filter(|_| dim.is_main()) {
        Some(claims) => claims.home(player),
        None => st.waypoints.as_ref()?.home(player.0, dim.as_str()),
    }
}
