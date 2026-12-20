//! 背包槽位命令的执行：只改发令玩家自己的服务端背包。

use super::command::{AuthorityCommand, CommandReceipt};
use super::recovery::NOT_EXECUTED;
use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_mod_player::{InvKind, InvOp, Op};
use mw_session::{OpId, PlayerId};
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
    let applied = st.ensure_player(player, ticket, now).and_then(|()| {
        let kind = kind_of(kind).ok_or_else(|| anyhow!("unknown inventory kind"))?;
        let inv = InvOp {
            kind,
            slot,
            slot2,
            button,
        };
        let expect = (expect_rev != 0).then_some(expect_rev);
        st.players.apply(player, Op::Inv(inv), expect, now)
    });
    match applied {
        Ok(revision) => {
            let receipt = CommandReceipt {
                chunk: ChunkPos::new(0, 0, 0),
                revision,
                placements: 0,
            };
            st.sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"))?;
            st.sessions.disconnected(player, now);
            Ok(receipt)
        }
        Err(_) => {
            let saved = st.sessions.commit(player, op, NOT_EXECUTED.to_vec());
            st.sessions.disconnected(player, now);
            saved.map_err(|_| anyhow!("session commit failed"))?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}
