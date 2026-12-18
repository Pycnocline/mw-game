use crate::Units;
pub const REMOTE_CAP: Units = 10000;
pub const REMOTE_UPKEEP: Units = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemoteSettle {
    pub delivered: Units,
    pub a_draw: Units,
    pub b_upkeep: Units,
    pub b_deficit: Units,
    pub waiting: Option<RemoteWait>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteWait {
    LinkFull,
}

/// Both paired terminals owe their fixed upkeep even when no load fits.
/// The sender's reservation reduces its transferable surplus first.
pub fn remote_settle(a_surplus: Units, b_demand: Units) -> RemoteSettle {
    let delivered = a_surplus
        .saturating_sub(REMOTE_UPKEEP)
        .min(b_demand)
        .min(REMOTE_CAP);
    RemoteSettle {
        delivered,
        a_draw: delivered + REMOTE_UPKEEP,
        b_upkeep: REMOTE_UPKEEP,
        b_deficit: (b_demand - delivered).saturating_add(REMOTE_UPKEEP),
        waiting: (delivered == REMOTE_CAP && b_demand > REMOTE_CAP).then_some(RemoteWait::LinkFull),
    }
}
