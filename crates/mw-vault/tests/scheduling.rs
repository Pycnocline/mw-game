mod common;

use common::*;
use mw_vault::card::{
    Amount, CardBook,
    CardKind::{Assembly, Process},
};
use mw_vault::engine::{Engine, Stall, SubmitError};
use mw_vault::job::{Receipt, State};
use mw_vault::plan::{Expansion, FirstMaker};
use mw_vault::processor::Processor;

#[test]
fn an_existing_target_finishes_immediately_without_moving_stock() {
    let mut e = Engine::new(book());
    let mut v = vault_with(&[(PLATE, 5)]);
    let id = e
        .submit(1, &mut v, &[req(PLATE, 3)], &FirstMaker, big())
        .unwrap();
    let job = e.job(id).unwrap();
    assert_eq!(job.state, State::Done);
    assert!(job.pool.is_empty() && job.flights.is_empty());
    assert!(!e.cancel(id, &mut v));
    assert_eq!(
        e.submit(1, &mut v, &[req(PLATE, 4)], &FirstMaker, big()),
        Err(SubmitError::NotConfirmable)
    );
    assert_eq!(v.total(ITEM, PLATE), 5);
}

#[test]
fn a_ready_sibling_cannot_take_the_only_seed_of_a_reversible_chain() {
    // One ingot makes two plates. One spare plate can become the second
    // ingot. If card 1 steals the seed before card 3, both cards 2 and 3 wait forever.
    let mut b = CardBook::new();
    b.add(card(1, Assembly, &[(INGOT, 1)], (GEAR, 1), 1, None));
    b.add(card(2, Assembly, &[(PLATE, 1)], (INGOT, 1), 1, None));
    b.add(card(3, Assembly, &[(INGOT, 1)], (PLATE, 2), 1, None));
    let mut e = Engine::new(b);
    let mut v = vault_with(&[(INGOT, 1)]);
    let id = e
        .submit(
            1,
            &mut v,
            &[req(PLATE, 1), req(GEAR, 1)],
            &FirstMaker,
            big(),
        )
        .unwrap();
    assert_eq!(e.job(id).unwrap().flights[0].card, 3);
    e.advance(3, &mut v);
    assert_eq!(e.job(id).unwrap().state, State::Done);
    assert_eq!((v.total(ITEM, PLATE), v.total(ITEM, GEAR)), (1, 1));
}

#[test]
fn unstall_cannot_backdate_the_next_batch_or_mutate_its_recipe() {
    let mut e = Engine::new(book());
    let mut v = vault_with(&[(INGOT, 2)]);
    let id = e
        .submit(1, &mut v, &[req(PLATE, 2)], &FirstMaker, big())
        .unwrap();
    e.stall(100, Stall::OutputFull);
    e.advance(12_000, &mut v);
    e.advance(100, &mut v);
    e.book = CardBook::new();
    e.unstall(100);
    e.advance(12_001, &mut v);
    let second = e.job(id).unwrap().flights[0];
    assert_eq!((second.start, second.due), (12_000, 14_000));
    e.advance(14_000, &mut v);
    assert_eq!(e.job(id).unwrap().state, State::Done);
    assert_eq!(v.total(ITEM, PLATE), 2);
}

#[test]
fn output_slots_hold_the_core_and_excess_and_replays_are_accounted_once() {
    let mut b = CardBook::new();
    let mut c = card(1, Process, &[(INGOT, 1)], (PLATE, 1), 1, Some(7));
    c.outputs.push(Amount::item(ROD, 2));
    b.add(c);
    let mut v = vault_with(&[(INGOT, 1)]);
    let mut e = Engine::new(b);
    let job = e
        .submit(1, &mut v, &[req(PLATE, 1)], &FirstMaker, big())
        .unwrap();
    let r = Receipt {
        job,
        batch: 0,
        output: 1,
    };
    assert!(!e.receive(r, ITEM, ROD, 2, &mut v), "early");
    e.stall(7, Stall::NoPower);
    e.advance(2, &mut v);
    assert!(!e.receive(r, ITEM, PLATE, 2, &mut v), "wrong kind");
    assert!(!e.receive(r, ITEM, ROD, 1, &mut v), "incomplete");
    assert!(!e.receive(Receipt { batch: 9, ..r }, ITEM, ROD, 2, &mut v));
    assert!(e.receive(r, ITEM, ROD, 3, &mut v));
    assert!(!e.receive(r, ITEM, ROD, 3, &mut v));
    assert_eq!(e.job(job).unwrap().flights.len(), 1);
    assert_eq!(v.total(ITEM, ROD), 1);
    assert_eq!(e.job(job).unwrap().pool[&(ITEM, ROD)], 2);
    e.unstall(7);
    e.advance(2, &mut v);
    assert_eq!(e.job(job).unwrap().state, State::Done);
    assert!(!e.receive(r, ITEM, ROD, 3, &mut v));
    assert_eq!((v.total(ITEM, ROD), v.total(ITEM, PLATE)), (3, 1));
}

#[test]
fn a_blocked_machine_cannot_claim_an_assembly_or_start_new_batches() {
    let mut b = CardBook::new();
    b.add(card(
        1,
        Process,
        &[(INGOT, 1)],
        (PLATE, 1),
        3,
        Some(u32::MAX),
    ));
    b.add(card(2, Assembly, &[(INGOT, 1)], (ROD, 1), 2, None));
    let mut e = Engine::new(b);
    let mut v = vault_with(&[(INGOT, 2)]);
    e.stall(u32::MAX, Stall::Isolated);
    let id = e
        .submit(1, &mut v, &[req(PLATE, 1), req(ROD, 1)], &FirstMaker, big())
        .unwrap();
    e.advance(5, &mut v);
    assert_eq!(e.job(id).unwrap().pool[&(ITEM, ROD)], 1);
    assert!(e.job(id).unwrap().flights.is_empty());
    e.unstall(u32::MAX);
    e.advance(8, &mut v);
    assert_eq!(e.job(id).unwrap().state, State::Done);
}

#[test]
fn randomized_slices_and_core_counts_match_the_material_balance() {
    let mut seed = 0x5a17_2012_u64;
    let mut draw = |n| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) % n
    };
    for _ in 0..256 {
        let (gears, plates, rods, ingots) = (1 + draw(24), draw(24), draw(24), draw(72));
        let press = (2 * gears).saturating_sub(plates);
        let mill = (2 * gears).saturating_sub(rods).div_ceil(2);
        let need = press + mill;
        let mut v = vault_with(&[(PLATE, plates), (ROD, rods), (INGOT, ingots)]);
        let mut e = Engine::new(book());
        let reqs = [req(GEAR, gears)];
        let s = v.available();
        let mut slice = Expansion::new(&e.book, &s, &reqs, &FirstMaker);
        while !slice.advance(1 + draw(6) as usize) {}
        let plan = slice.finish();
        assert_eq!(plan, e.preview(&v, &reqs, &FirstMaker));
        assert_eq!(plan.volume, need + 4 * gears);
        let cpu = Processor::from_tiers(&[1 + draw(4) as u8], &[3]);
        let result = e.submit(1, &mut v, &reqs, &FirstMaker, cpu);
        if ingots < need {
            assert_eq!(plan.missing, stock(&[(INGOT, need - ingots)]));
            assert_eq!(result, Err(SubmitError::NotConfirmable));
            assert_eq!(v.available(), s);
        } else {
            let id = result.unwrap();
            let mut time = 0;
            // One core cannot take longer than the sum of all batch times.
            let bound = press * 2000 + mill * 3000 + gears * 1000;
            while time < bound {
                time = (time + 1 + draw(12000)).min(bound);
                e.advance(time, &mut v);
                assert!(e.job(id).unwrap().flights.len() <= cpu.parallel as usize);
            }
            assert_eq!(e.job(id).unwrap().state, State::Done);
            assert_eq!(v.total(ITEM, GEAR), gears);
            assert_eq!(v.total(ITEM, INGOT), ingots - need);
            assert_eq!(v.total(ITEM, PLATE), plates + press - 2 * gears);
            assert_eq!(v.total(ITEM, ROD), rods + 2 * mill - 2 * gears);
        }
    }
}

#[test]
fn even_an_unloaded_store_cannot_cause_return_counters_to_wrap() {
    let mut b = CardBook::new();
    b.add(card(1, Assembly, &[(INGOT, 1)], (PLATE, u64::MAX), 1, None));
    let mut e = Engine::new(b);
    let mut v = vault_with(&[(INGOT, 2)]);
    let request = [req(PLATE, 1)];
    e.submit(1, &mut v, &request, &FirstMaker, big()).unwrap();
    // All outputs must still be representable if the last disk is detached.
    assert_eq!(
        e.submit(2, &mut v, &request, &FirstMaker, big()),
        Err(SubmitError::NotConfirmable)
    );
    assert_eq!(v.remove_disk(1).unwrap().count(INGOT), 1);
    e.advance(1, &mut v);
    assert_eq!(e.overflow[&(ITEM, PLATE)], u64::MAX);
}

#[test]
fn impossible_start_time_rejects_the_request_before_any_debit() {
    let mut e = Engine::new(book());
    let mut v = vault_with(&[(INGOT, 1)]);
    e.advance(u64::MAX - 1, &mut v);
    assert_eq!(
        e.submit(1, &mut v, &[req(PLATE, 1)], &FirstMaker, big()),
        Err(SubmitError::NotConfirmable)
    );
    assert_eq!(v.total(ITEM, INGOT), 1);
}
