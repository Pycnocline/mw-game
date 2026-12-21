//! 跃迁门网络后期组验收：读分片，驱动 `world_gate_network_later`。期望值按 Issue 说明列手工推导。
mod world_later_support;
use mw_gates::world_gate_network_later::*;
use mw_gates::{Address, BookError, CopyError, LinkPhase};
use world_later_support::*;

const G: &str = "world-gate-network-later";

#[test]
fn shard_matches_plan() {
    assert_eq!(shard_ids(G), plan_ids(G));
    assert_eq!(shard_ids(G).len(), 7);
    assert!(has_readme(G));
    assert_eq!(
        (
            kind_count(G, "item"),
            kind_count(G, "block"),
            kind_count(G, "trigger")
        ),
        (4, 2, 1)
    );
    assert!(entry_text(G, "base:gate_dial_crystal").contains("\"provisional\": true"));
    assert!(entry_text(G, "base:gate_dial_crystal").contains("\"book_slots\": 12"));
}

#[test]
fn frame_shows_outline_without_core_crystal() {
    assert_eq!(frame_view(false), FrameView::Outline);
    assert_eq!(frame_view(true), FrameView::Complete);
}

#[test]
fn dial_crystal_sets_twelve_slots_and_upgrades_only_add() {
    assert!(!controller_can_dial(false));
    assert!(controller_can_dial(true));
    let mut book = book_for_crystal(Some(BASE_BOOK_SLOTS));
    for i in 1..=12u64 {
        write_card(&mut book, Address(i), "x").unwrap();
    }
    assert_eq!(
        write_card(&mut book, Address(13), "x"),
        Err(BookError::Full)
    );
    let bigger = upgraded_slots(BASE_BOOK_SLOTS, 4);
    assert_eq!(bigger, 16);
    assert!(bigger >= BASE_BOOK_SLOTS);
    assert_eq!(upgraded_slots(u32::MAX, 5), u32::MAX);
    // 没有晶体时一条也写不进。
    let mut none = book_for_crystal(None);
    assert_eq!(write_card(&mut none, Address(1), "x"), Err(BookError::Full));
}

#[test]
fn address_card_writes_once_and_copy_follows_policy() {
    let mut book = book_for_crystal(Some(12));
    write_card(&mut book, Address(7), "远端").unwrap();
    assert_eq!(
        write_card(&mut book, Address(7), "again"),
        Err(BookError::Duplicate)
    );
    assert_eq!(card_copy_cost(true, true), Ok(1));
    assert_eq!(card_copy_cost(false, true), Ok(1));
    assert_eq!(card_copy_cost(true, false), Err(CopyError::SharingDisabled));
}

#[test]
fn signal_port_emits_open_incoming_closed() {
    use LinkPhase as P;
    assert_eq!(
        signal_on_change(P::Closed, P::Dialing, false),
        Some(GateSignal::Incoming)
    );
    assert_eq!(signal_on_change(P::Closed, P::Dialing, true), None);
    assert_eq!(
        signal_on_change(P::Dialing, P::Open, true),
        Some(GateSignal::Open)
    );
    assert_eq!(
        signal_on_change(P::Open, P::Closed, false),
        Some(GateSignal::Closed)
    );
    assert_eq!(signal_on_change(P::Open, P::Open, false), None);
}

#[test]
fn access_panel_rejects_unlisted_callers_without_charge() {
    let open = AccessPanel::default();
    assert!(open.accepts(Address(9)));
    let mut p = AccessPanel::installed();
    assert!(!p.accepts(Address(9)));
    p.allow(Address(9));
    p.allow(Address(9));
    assert!(p.accepts(Address(9)));
    assert!(!p.accepts(Address(10)));
    assert_eq!(AccessPanel::rejected_charge(), 0);
    assert!(p.revoke(Address(9)));
    assert!(!p.revoke(Address(9)));
    assert!(!p.accepts(Address(9)));
}

#[test]
fn first_gate_trophy_needs_both_ends_built_and_a_pass() {
    assert!(first_gate_trophy(true, true, true));
    assert!(!first_gate_trophy(true, false, true));
    assert!(!first_gate_trophy(true, true, false));
}
