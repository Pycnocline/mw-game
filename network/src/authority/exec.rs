//! 权威命令执行与会话幂等门禁逻辑（运行在独占 `World` 的模拟线程上）。

use super::command::{AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use crate::dimension::DimScope;
use anyhow::{anyhow, bail, Context, Result};
use mw_session::{Admit, OpId, Phase};
use mw_world::ChunkPos;

pub(super) fn execute_command(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    op: OpId,
    scope: &DimScope,
    raw: &[u8],
    cmd: &AuthorityCommand,
    _target_chunk: ChunkPos,
) -> Result<CommandReceipt> {
    let (player, generation) = st
        .grants
        .authorize_cmd(ticket, cmd)
        .context("command access denied")?;
    // 与写入同在模拟线程判定：入队之后才发生的维度切换，也会让这条在途写请求作废。
    st.dims
        .admit(player, scope)
        .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
    let digest = super::recovery::command_digest(generation, scope, raw);
    let now = st.started.elapsed().as_millis() as u64;
    st.active_players.insert(player, now);
    st.sessions.expire(player, now);
    if matches!(st.sessions.phase(player), Phase::Suspended { .. }) {
        st.sessions
            .resume(player, generation, 0, now, 0)
            .map_err(|_| anyhow!("resume denied"))?;
    } else {
        st.sessions.secure_verified(player);
        st.sessions
            .authenticated(player, generation)
            .map_err(|_| anyhow!("login denied"))?;
    }
    let replay = match st.sessions.submit(player, op, digest) {
        Ok(Admit::New) => None,
        Ok(Admit::Replay(receipt)) if receipt.head() == super::recovery::NOT_EXECUTED => {
            st.sessions.disconnected(player, now);
            return Err(crate::RequestError::Rejected.into());
        }
        Ok(Admit::Replay(receipt)) => Some(CommandReceipt::decode(&receipt.to_bytes())?),
        Ok(Admit::InFlight) => {
            st.sessions.disconnected(player, now);
            return Err(crate::RequestError::Busy.into());
        }
        // 回执已被淘汰：不重新执行，要求客户端先重新取权威状态。
        Ok(Admit::Stale { .. }) => {
            st.sessions.disconnected(player, now);
            return Err(crate::RequestError::ResyncRequired.into());
        }
        _ => {
            st.sessions.disconnected(player, now);
            bail!("command rejected or conflicted");
        }
    };
    if let Some(receipt) = replay {
        st.sessions.disconnected(player, now);
        return Ok(receipt);
    }
    // 旧客户端把挖掘编码成放置空气：按 Break 处理，走同一套工具、触达与掉落规则。
    // 客户端改发 Break 之后可删除这条兼容。
    let converted = legacy_dig(cmd);
    let cmd = converted.as_ref().unwrap_or(cmd);
    // 盘架、装配台、供料口和机柜里还有东西时不让拆：服务端还不会把它们掉出来。
    if let AuthorityCommand::Break { pos, .. } = cmd {
        if st.factory.as_mut().is_some_and(|f| f.vault_holds(*pos)) {
            let saved = st.seal_not_executed(player, op, digest, now);
            st.sessions.disconnected(player, now);
            saved?;
            return Err(crate::RequestError::Rejected.into());
        }
    }
    // 只有在写入前确定不执行，且把结论封存在原操作号下，才允许查询返回 NotExecuted。
    match cmd {
        AuthorityCommand::PlaceBlock { .. } => {
            super::exec_place::run_place(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Inv { .. } => {
            super::exec_inv::run_inv(st, ticket, player, op, digest, cmd, now)
        }
        AuthorityCommand::Attack { .. } => {
            super::exec_attack::run_attack(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Village { .. } => {
            super::exec_village::run_village(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Boat { .. } => {
            super::exec_vehicle::run_vehicle(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Vehicle { .. } => {
            super::exec_fleet::run_fleet(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Deck(_) => {
            super::exec_deck::run_deck(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Crew { .. } => {
            super::exec_crew::run_crew(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::FeedHound { .. } => {
            super::exec_attack::run_feed(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::TendAnimal { .. } => {
            let done = super::husbandry::tend::run(st, ticket, (player, op, now, digest), cmd);
            super::exec_life::settle(st, (player, op, digest), now, done)
        }
        AuthorityCommand::Craft { .. }
        | AuthorityCommand::GridClear
        | AuthorityCommand::Throw { .. }
        | AuthorityCommand::Palette { .. } => {
            super::exec_craft::run_craft_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Factory { .. } => {
            super::exec_factory::run_factory_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Vault { .. } => {
            super::exec_vault::run_vault_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Intent { .. } => {
            super::exec_intent::run_intent(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Respawn => {
            super::exec_respawn::run_respawn(st, ticket, (player, op, digest), now)
        }
        AuthorityCommand::Eat { .. }
        | AuthorityCommand::Door { .. }
        | AuthorityCommand::Sleep { .. } => {
            super::exec_life::run_life_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Interact { .. } => {
            super::exec_blocks::run_interact(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Area { .. } => {
            super::area::run_area(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Chip { .. } => {
            super::circuit_chip::run_chip(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Enchant(_) => {
            super::exec_enchant::run_enchant_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Break { .. }
        | AuthorityCommand::Use { .. }
        | AuthorityCommand::Pickup { .. }
        | AuthorityCommand::Container { .. } => {
            super::exec_act::run_act(st, ticket, (player, op, digest), cmd, now)
        }
    }
}

/// 放置 `base:air` 即旧客户端的挖掘：转成不核对区块修订的 Break，命中面取 +y。
fn legacy_dig(cmd: &AuthorityCommand) -> Option<AuthorityCommand> {
    match cmd {
        AuthorityCommand::PlaceBlock { pos, block } if block == "base:air" => {
            Some(AuthorityCommand::Break {
                pos: *pos,
                face: 2,
                expect_chunk_rev: 0,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod legacy_dig_tests {
    use super::*;

    #[test]
    fn placing_air_becomes_break_and_other_blocks_stay() {
        let air = AuthorityCommand::PlaceBlock {
            pos: [1, 2, 3],
            block: "base:air".into(),
        };
        assert_eq!(
            legacy_dig(&air),
            Some(AuthorityCommand::Break {
                pos: [1, 2, 3],
                face: 2,
                expect_chunk_rev: 0
            })
        );
        let stone = AuthorityCommand::PlaceBlock {
            pos: [1, 2, 3],
            block: "base:stone".into(),
        };
        assert_eq!(legacy_dig(&stone), None);
    }
}
