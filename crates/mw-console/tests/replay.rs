use mw_console::{Ledger, LedgerCheck, TicketError, Tickets, TICKET_MS};
use std::collections::BTreeMap;

#[test]
fn issuing_again_cannot_revive_consumed_ticket_even_after_restore() {
    let mut t = Tickets::new();
    t.issue(8, 1, 42, 100);
    t.redeem(8, 1, 42, 101).unwrap();
    let consumed = t.encode();
    for mut state in [t, Tickets::decode(&consumed).unwrap()] {
        state.issue(8, 1, 42, 100);
        state.issue(8, 2, 43, 102);
        state.prune(100 + TICKET_MS - 1);
        assert_eq!(state.encode(), consumed);
        assert_eq!(state.redeem(8, 1, 42, 103), Err(TicketError::Unknown));
        assert_eq!(state.redeem(8, 2, 43, 103), Err(TicketError::Unknown));
        state.prune(100 + TICKET_MS);
        assert_eq!(state, Tickets::new());
    }
}

#[test]
fn replacement_at_expiry_matches_pruning_first() {
    let mut original = Tickets::new();
    original.issue(7, 1, 10, 100);
    original.issue(8, 1, 10, 100);
    original.issue(9, 1, 10, 100);
    original.redeem(8, 1, 10, 101).unwrap();
    // A retry shortly before the deadline must not refresh the binding.
    let end = 100 + TICKET_MS;
    original.issue(7, 2, 20, end - 1);
    assert_eq!(original.redeem(9, 1, 10, end), Err(TicketError::Expired));
    let mut pruned = Tickets::decode(&original.encode()).unwrap();
    pruned.prune(end);
    for t in [&mut original, &mut pruned] {
        for id in [7, 8, 9] {
            t.issue(id, 2, 20, end);
            // A delayed replay of the old issue cannot replace a newer record.
            t.issue(id, 1, 10, 100);
            assert_eq!(t.redeem(id, 1, 10, end), Err(TicketError::Mismatch));
            t.redeem(id, 2, 20, end + TICKET_MS - 1).unwrap();
        }
    }
    assert_eq!(original, pruned);
}

#[test]
fn ticket_tables_are_scoped_by_authenticated_account() {
    let mut accounts = BTreeMap::from([(10, Tickets::new()), (11, Tickets::new())]);
    accounts.get_mut(&10).unwrap().issue(7, 1, 42, 0);
    let mut restored: BTreeMap<_, _> = accounts
        .iter()
        .map(|(&id, table)| (id, Tickets::decode(&table.encode()).unwrap()))
        .collect();
    // Both accounts have a device numbered 1. The second account has no ticket.
    assert_eq!(
        restored.get_mut(&11).unwrap().redeem(7, 1, 42, 1),
        Err(TicketError::Unknown)
    );
    restored.get_mut(&10).unwrap().redeem(7, 1, 42, 1).unwrap();
}

#[test]
fn device_local_operation_numbers_are_mapped_before_ledger_lookup() {
    // Stand-in for the gateway's durable (account, device, local op) mapping.
    let assigned = BTreeMap::from([((10, 1, 1), 31), ((10, 2, 1), 32)]);
    let mut l = Ledger::new();
    for device in [1, 2] {
        let op = assigned[&(10, device, 1)];
        assert_eq!(l.check(10, op, 42), LedgerCheck::New);
        l.commit(10, op, 42, vec![device], 10);
    }
    let restored = Ledger::decode(&l.encode()).unwrap();
    for device in [2, 1] {
        let op = assigned[&(10, device, 1)];
        assert_eq!(
            restored.check(10, op, 42),
            LedgerCheck::Replay(vec![device])
        );
        assert_eq!(restored.check(10, op, 43), LedgerCheck::Conflict);
    }
}
