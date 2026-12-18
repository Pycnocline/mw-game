mod common;

use std::collections::BTreeMap;

use common::*;
use mw_vault::card::CardKind;
use mw_vault::engine::{Engine, Stall, SubmitError, Wait};
use mw_vault::job::{Receipt, State};
use mw_vault::plan::{FirstMaker, Overrides};
use mw_vault::processor::Processor;
use mw_vault::restock::{Commitments, Restock};

#[test]
fn a_job_finishes_with_gears_surplus_rod_and_leftover_ingots() {
    let mut v = vault_with(&[(PLATE, 3), (ROD, 1), (INGOT, 20)]);
    let mut e = Engine::new(book());
    let id = e
        .submit(1, &mut v, &[req(GEAR, 5)], &FirstMaker, big())
        .unwrap();
    // Reserved stock left the network at confirmation.
    assert_eq!(v.total(ITEM, INGOT), 8);
    e.advance(1_000_000, &mut v);
    assert_eq!(e.job(id).unwrap().state, State::Done);
    let got: Vec<_> = [GEAR, ROD, INGOT, PLATE]
        .iter()
        .map(|&k| v.total(ITEM, k))
        .collect();
    assert_eq!(got, [5, 1, 8, 0]);
}

#[test]
fn missing_materials_block_confirmation_and_leave_stock_alone() {
    let mut v = vault_with(&[(PLATE, 3), (ROD, 1), (INGOT, 10)]);
    let mut e = Engine::new(book());
    let plan = e.preview(&v, &[req(GEAR, 5)], &FirstMaker);
    assert_eq!(plan.missing[&(ITEM, INGOT)], 2);
    assert!(!plan.confirmable());
    assert_eq!(
        e.submit(1, &mut v, &[req(GEAR, 5)], &FirstMaker, big()),
        Err(SubmitError::NotConfirmable)
    );
    assert_eq!(v.total(ITEM, INGOT), 10);
}

#[test]
fn one_core_runs_batches_one_after_another() {
    let mut v = vault_with(&[(INGOT, 20)]);
    let mut e = Engine::new(book());
    let one = Processor::from_tiers(&[1], &[1]);
    let id = e.submit(1, &mut v, &two_cards(), &FirstMaker, one).unwrap();
    e.advance(9_999, &mut v);
    assert_eq!(e.job(id).unwrap().state, State::Running);
    e.advance(10_000, &mut v);
    assert_eq!(
        e.job(id).unwrap().state,
        State::Done,
        "2 + 2 + 3 + 3 seconds"
    );
    assert_eq!((v.total(ITEM, PLATE), v.total(ITEM, ROD)), (2, 4));
}

#[test]
fn two_cores_overlap_and_finish_at_six_seconds_whatever_the_step_size() {
    for step in [1u64, 250, 1_000, 6_000] {
        let mut v = vault_with(&[(INGOT, 20)]);
        let mut e = Engine::new(book());
        let two = Processor::from_tiers(&[2], &[1]);
        let id = e.submit(1, &mut v, &two_cards(), &FirstMaker, two).unwrap();
        let mut t = 0;
        while t < 5_999 {
            t = (t + step).min(5_999);
            e.advance(t, &mut v);
        }
        assert_eq!(e.job(id).unwrap().state, State::Running, "step {step}");
        e.advance(6_000, &mut v);
        assert_eq!(e.job(id).unwrap().state, State::Done, "step {step}");
    }
}

#[test]
fn cancelling_releases_unissued_inputs_and_lets_running_batches_land_publicly() {
    let mut v = vault_with(&[(INGOT, 20)]);
    let mut e = Engine::new(book());
    let one = Processor::from_tiers(&[1], &[1]);
    let id = e.submit(1, &mut v, &two_cards(), &FirstMaker, one).unwrap();
    assert_eq!(v.total(ITEM, INGOT), 16);
    e.advance(3_000, &mut v);
    assert!(e.cancel(id, &mut v));
    // Four ingots were reserved, two are in the press batches: the other two are back.
    assert_eq!(v.total(ITEM, INGOT), 18);
    assert!(!e.cancel(id, &mut v), "a second cancel changes nothing");
    assert_eq!(v.total(ITEM, INGOT), 18);
    e.advance(4_000, &mut v);
    assert_eq!(v.total(ITEM, PLATE), 2, "both plates are in public storage");
    assert_eq!(v.total(ITEM, ROD), 0);
}

#[test]
fn receipts_are_counted_once_and_unrelated_arrivals_go_to_public_storage() {
    let mut b = book();
    let mut alt = card(
        13,
        CardKind::Process,
        &[(INGOT, 1)],
        (PLATE, 1),
        1_000,
        Some(102),
    );
    alt.priority = -1;
    b.add(alt);
    let mut v = vault_with(&[(INGOT, 10)]);
    let mut e = Engine::new(b);
    let a = e
        .submit(
            1,
            &mut v,
            &[req(PLATE, 1)],
            &Overrides(BTreeMap::from([((ITEM, PLATE), 10)])),
            big(),
        )
        .unwrap();
    let bj = e
        .submit(
            2,
            &mut v,
            &[req(PLATE, 1)],
            &Overrides(BTreeMap::from([((ITEM, PLATE), 13)])),
            big(),
        )
        .unwrap();
    e.cancel(a, &mut v);
    e.advance(1_000, &mut v);
    assert_eq!(v.total(ITEM, PLATE), 1, "B delivered first");
    assert_eq!(e.job(bj).unwrap().state, State::Done);
    e.advance(2_000, &mut v);
    assert_eq!(v.total(ITEM, PLATE), 2);
    // Replaying a receipt adds nothing.
    let replay = Receipt {
        job: bj,
        batch: 0,
        output: 0,
    };
    assert!(!e.receive(replay, ITEM, PLATE, 1, &mut v));
    assert_eq!(v.total(ITEM, PLATE), 2);
}

#[test]
fn the_same_operation_number_returns_the_original_job() {
    let mut v = vault_with(&[(INGOT, 20)]);
    let mut e = Engine::new(book());
    let a = e
        .submit(7, &mut v, &[req(PLATE, 2)], &FirstMaker, big())
        .unwrap();
    let again = e
        .submit(7, &mut v, &[req(PLATE, 2)], &FirstMaker, big())
        .unwrap();
    assert_eq!(a, again);
    assert_eq!(v.total(ITEM, INGOT), 18, "reserved once");
}

#[test]
fn a_stalled_machine_times_out_after_three_times_the_declared_duration() {
    let mut v = vault_with(&[(INGOT, 20)]);
    let mut e = Engine::new(book());
    let id = e
        .submit(1, &mut v, &[req(PLATE, 1)], &FirstMaker, big())
        .unwrap();
    e.stall(100, Stall::OutputFull);
    e.advance(5_999, &mut v);
    assert_eq!(e.wait_of(id), Wait::Nothing);
    e.advance(6_001, &mut v);
    assert_eq!(
        e.wait_of(id),
        Wait::Timeout {
            machine: 100,
            reason: Some(Stall::OutputFull)
        }
    );
    // No automatic resend: still one batch in flight, and it lands once the machine frees up.
    assert_eq!(e.job(id).unwrap().flights.len(), 1);
    e.unstall(100);
    e.advance(6_002, &mut v);
    assert_eq!(e.job(id).unwrap().state, State::Done);
    assert_eq!(v.total(ITEM, PLATE), 1);
}

#[test]
fn restock_orders_only_the_gap_and_phase_changes_never_reorder() {
    let r = Restock {
        target: 20,
        cap: 100,
    };
    let mut c = Commitments {
        requested: 3,
        in_progress: 0,
        in_transit: 5,
    };
    assert_eq!(r.order(12, &c), 0);
    c.start(3);
    assert_eq!(r.order(12, &c), 0);
    c.ship(3);
    assert_eq!(r.order(12, &c), 0);
    c.land(8);
    assert_eq!(r.order(20, &c), 0, "everything landed");
    assert_eq!(r.order(5, &Commitments::default()), 15);
    assert_eq!(
        Restock {
            target: 500,
            cap: 64
        }
        .order(0, &Commitments::default()),
        64
    );
}
