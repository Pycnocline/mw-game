//! 背包槽位命令的执行：只改发令玩家自己的服务端背包。

use super::command::{AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_journal::Handoff;
use mw_mod_player::{InvKind, InvOp, Op};
use mw_runtime::action::Stage;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::ChunkPos;

fn kind_of(code: u8) -> Option<InvKind> {
    match code {
        0 => Some(InvKind::Click),
        1 => Some(InvKind::Drag),
        2 => Some(InvKind::QuickMove),
        3 => Some(InvKind::Select),
        _ => None,
    }
}

/// 已通过票据与会话准入的背包命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_inv(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    op: OpId,
    digest: Digest,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Inv {
        kind,
        slot,
        slot2,
        button,
        expect_rev,
    } = *cmd
    else {
        return Err(anyhow!("not an inventory command"));
    };
    let planned = st.ensure_player(player, ticket, now).and_then(|()| {
        let kind = kind_of(kind).ok_or_else(|| anyhow!("unknown inventory kind"))?;
        let inv = InvOp {
            kind,
            slot,
            slot2,
            button,
        };
        let expect = (expect_rev != 0).then_some(expect_rev);
        st.players.plan(player, Op::Inv(inv), expect)
    });
    match planned {
        Ok(stage) => {
            // 先落日志再提交：玩家域提交不可失败，修订加一即回执里的新修订。
            let (pre, local) = (st.players.stable_rev(player), st.players.rev(player));
            let bump = u64::from(!Stage::is_empty(&stage));
            let receipt = CommandReceipt {
                chunk: ChunkPos::new(0, 0, 0),
                revision: local + bump,
                placements: 0,
            };
            let bytes = receipt.encode();
            let record = AuthorityState::player_record(
                (player, op, now, digest),
                Handoff::None,
                (pre, pre + bump),
                Stage::encode(&stage),
                &bytes,
            );
            if let Err(e) = st.log_applied(&record) {
                st.sessions.abort(player, op);
                st.sessions.disconnected(player, now);
                return Err(e);
            }
            let revision = st.players.commit_player(player, stage, now);
            debug_assert_eq!(revision, receipt.revision);
            st.sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"))?;
            st.sessions.disconnected(player, now);
            Ok(receipt)
        }
        Err(_) => {
            let saved = st.seal_not_executed(player, op, digest, now);
            st.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}
