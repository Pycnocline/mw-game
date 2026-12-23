//! 区块锚单台设备的状态转移与内部加载票协同（到期、宽限、续期、复电重试与所有权核对）。

use super::types::{
    AnchorState, ChunkAnchor, CHUNK_ANCHOR_GRACE_MS, CHUNK_ANCHOR_RADIUS_H, CHUNK_ANCHOR_RADIUS_V,
};
use mw_world::{LoadTicket, LoadTickets, TicketSource};

pub(super) fn step_anchor(
    anchor: &mut ChunkAnchor,
    now_ms: u64,
    powered: bool,
    tickets: &mut LoadTickets,
) {
    // 1. 先检查宽限是否已满 60 秒游戏时间，确保先失效再按当前供电判定是否重新申请。
    if let AnchorState::Grace { unpowered_since_ms } = anchor.state {
        if now_ms >= unpowered_since_ms.saturating_add(CHUNK_ANCHOR_GRACE_MS) {
            remove_owned_ticket(anchor, tickets);
            anchor.ticket_id = None;
            anchor.state = AnchorState::Expired;
        }
    }

    // 2. 按当前状态与供电结果转移，并保持 LoadTickets 中的票据与到期时间同步。
    match &anchor.state {
        AnchorState::Powered => {
            if !powered {
                let expires = now_ms.saturating_add(CHUNK_ANCHOR_GRACE_MS);
                if ensure_ticket(anchor, Some(expires), Some(now_ms), now_ms, tickets) {
                    anchor.state = AnchorState::Grace {
                        unpowered_since_ms: now_ms,
                    };
                }
            } else {
                ensure_ticket(anchor, None, None, now_ms, tickets);
            }
        }
        AnchorState::Grace { unpowered_since_ms } => {
            if powered {
                if ensure_ticket(anchor, None, None, now_ms, tickets) {
                    anchor.state = AnchorState::Powered;
                }
            } else {
                let since = *unpowered_since_ms;
                let expires = since.saturating_add(CHUNK_ANCHOR_GRACE_MS);
                ensure_ticket(anchor, Some(expires), Some(since), now_ms, tickets);
            }
        }
        AnchorState::Expired => {
            if powered {
                let _ = try_acquire(anchor, None, None, now_ms, tickets);
            }
        }
        AnchorState::WaitingBudget { .. } => {
            if powered {
                let _ = try_acquire(anchor, None, None, now_ms, tickets);
            } else {
                anchor.ticket_id = None;
                anchor.state = AnchorState::Expired;
            }
        }
    }
}

fn ensure_ticket(
    anchor: &mut ChunkAnchor,
    expires_at_ms: Option<u64>,
    grace_since_ms: Option<u64>,
    now_ms: u64,
    tickets: &mut LoadTickets,
) -> bool {
    if let Some(existing) = owned_ticket(anchor, tickets) {
        if existing.expires_at_ms != expires_at_ms {
            let _ = tickets.renew(existing.id, expires_at_ms);
        }
        return true;
    }
    anchor.ticket_id = None;
    try_acquire(anchor, expires_at_ms, grace_since_ms, now_ms, tickets)
}

fn try_acquire(
    anchor: &mut ChunkAnchor,
    expires_at_ms: Option<u64>,
    grace_since_ms: Option<u64>,
    now_ms: u64,
    tickets: &mut LoadTickets,
) -> bool {
    match tickets.add(
        TicketSource::Internal,
        anchor.owner,
        anchor.pos.chunk(),
        CHUNK_ANCHOR_RADIUS_H,
        CHUNK_ANCHOR_RADIUS_V,
        expires_at_ms,
        now_ms,
    ) {
        Ok(ticket) => {
            anchor.ticket_id = Some(ticket.id);
            anchor.state = match grace_since_ms {
                Some(unpowered_since_ms) => AnchorState::Grace { unpowered_since_ms },
                None => AnchorState::Powered,
            };
            true
        }
        Err(err) => {
            anchor.ticket_id = None;
            anchor.state = AnchorState::WaitingBudget {
                reason: err.to_string(),
            };
            false
        }
    }
}

fn owned_ticket(anchor: &ChunkAnchor, tickets: &LoadTickets) -> Option<LoadTicket> {
    let id = anchor.ticket_id?;
    tickets.get(id).filter(|t| {
        t.source == TicketSource::Internal
            && t.owner == anchor.owner
            && t.center == anchor.pos.chunk()
            && t.radius_h == CHUNK_ANCHOR_RADIUS_H
            && t.radius_v == CHUNK_ANCHOR_RADIUS_V
    })
}

pub(super) fn remove_owned_ticket(anchor: &ChunkAnchor, tickets: &mut LoadTickets) {
    if let Some(ticket) = owned_ticket(anchor, tickets) {
        tickets.remove(ticket.id);
    }
}
