mod common;

use common::*;
use mw_vault::card::{Amount, Card, CardBook, CardKind::Assembly};
use mw_vault::engine::{Engine, SubmitError};
use mw_vault::job::State;
use mw_vault::media::{Medium, Store};
use mw_vault::plan::{expand, Chooser, Expansion, FirstMaker, PlanError, Res};
use mw_vault::vault::PortAccess;

#[test]
fn a_catalyst_cannot_be_borrowed_from_the_batch_it_enables() {
    let mut b = CardBook::new();
    let mut c = card(5, Assembly, &[(INGOT, 2)], (PLATE, 1), 1, None);
    c.outputs.push(Amount::item(INGOT, 1));
    b.add(c);
    let s = stock(&[(INGOT, 1)]);
    let plan = expand(&b, &s, &[req(PLATE, 1)], &FirstMaker);
    assert_eq!(plan.missing, stock(&[(INGOT, 1)]));
    assert!(!plan.cycles.is_empty());
    assert!(!plan.confirmable());
    let mut e = Engine::new(b);
    let mut v = vault_with(&[(INGOT, 1)]);
    assert_eq!(
        e.submit(0, &mut v, &[req(PLATE, 1)], &FirstMaker, big()),
        Err(SubmitError::NotConfirmable)
    );
    assert_eq!(v.total(ITEM, INGOT), 1);
}

#[test]
fn later_branches_use_real_surplus_without_claiming_it_from_the_vault() {
    let mut b = CardBook::new();
    let mut c = card(10, Assembly, &[(INGOT, 1), (INGOT, 1)], (PLATE, 1), 2, None);
    c.outputs
        .extend([Amount::item(PLATE, 2), Amount::item(ROD, 1)]);
    b.add(c);
    b.add(card(
        11,
        Assembly,
        &[(PLATE, 1), (ROD, 1)],
        (GEAR, 1),
        3,
        None,
    ));
    let mut e = Engine::new(b);
    let mut v = vault_with(&[(INGOT, 2)]);
    let requests = [req(PLATE, 2), req(GEAR, 1)];
    let plan = e.preview(&v, &requests, &FirstMaker);
    assert!(plan.confirmable());
    assert_eq!(plan.used, stock(&[(INGOT, 2)]));
    assert_eq!(plan.volume, 4);
    let id = e.submit(1, &mut v, &requests, &FirstMaker, big()).unwrap();
    e.advance(5, &mut v);
    assert_eq!(e.job(id).unwrap().state, State::Done);
    assert_eq!((v.total(ITEM, PLATE), v.total(ITEM, GEAR)), (2, 1));
    assert_eq!((v.total(ITEM, INGOT), v.total(ITEM, ROD)), (0, 0));
}

#[test]
fn fluid_and_item_with_equal_keys_do_not_share_a_ledger() {
    let mut b = CardBook::new();
    let mut c = card(10, Assembly, &[(INGOT, 1)], (PLATE, 1), 1, None);
    c.inputs.push(Amount::fluid(INGOT, 20));
    b.add(c);
    let mut v = vault_with(&[(INGOT, 25)]);
    let mut e = Engine::new(b);
    let requests = [req(PLATE, 1)];
    let plan = e.preview(&v, &requests, &FirstMaker);
    assert_eq!(plan.missing[&(Medium::Fluid, INGOT)], 20);
    assert_eq!((plan.volume, plan.fluid_volume), (1, 20));
    v.add_disk(2, Store::disk(Medium::Fluid, 1).unwrap());
    v.insert(Medium::Fluid, INGOT, 25);
    let id = e.submit(1, &mut v, &requests, &FirstMaker, big()).unwrap();
    e.advance(1, &mut v);
    assert_eq!(e.job(id).unwrap().state, State::Done);
    assert_eq!(
        (v.total(ITEM, INGOT), v.total(Medium::Fluid, INGOT)),
        (24, 5)
    );
}

#[test]
fn read_only_stores_are_visible_but_never_reserved() {
    let mut v = vault_with(&[(INGOT, 1)]);
    let mut disk = Store::disk(ITEM, 1).unwrap();
    disk.insert(INGOT, 5);
    disk.read_only = true;
    v.add_disk(2, disk);
    v.attach(3, 30, PortAccess { read_only: true }, || {
        let mut s = Store::disk(ITEM, 1).unwrap();
        s.insert(INGOT, 5);
        s
    });
    let mut e = Engine::new(book());
    assert_eq!(v.total(ITEM, INGOT), 11);
    assert_eq!(v.available(), stock(&[(INGOT, 1)]));
    assert_eq!(
        e.submit(1, &mut v, &[req(PLATE, 2)], &FirstMaker, big()),
        Err(SubmitError::NotConfirmable)
    );
    assert_eq!(v.total(ITEM, INGOT), 11);
    assert_eq!(v.total(ITEM, PLATE), 0);
}

#[test]
fn a_deep_chain_can_be_paused_and_resumed_without_native_recursion() {
    let count = 10_000;
    let mut b = CardBook::new();
    for i in 1..=count {
        b.add(card(i, Assembly, &[(i - 1, 1)], (i, 1), 1, None));
    }
    let stock = stock(&[(0, 1)]);
    let requests = [req(count, 1)];
    let mut preview = Expansion::new(&b, &stock, &requests, &FirstMaker);
    assert!(!preview.advance(0));
    assert!(!preview.advance(count as usize));
    while !preview.advance(37) {}
    let plan = preview.finish();
    assert_eq!(plan.steps.len(), count as usize);
    assert_eq!(plan.volume, u64::from(count));
    assert_eq!(plan.used, stock);
    assert!(plan.confirmable());
}

struct WrongChoice;
impl Chooser for WrongChoice {
    fn pick(&self, _: Res, _: &[&Card]) -> Option<u32> {
        Some(11)
    }
}

#[test]
fn invalid_cards_overflow_and_invalid_choices_are_rejected_without_panics() {
    let mut b = book();
    assert!(!b.add(card(20, Assembly, &[(1, 1)], (2, 1), 0, None)));
    assert!(!b.add(card(20, Assembly, &[(1, 1)], (2, 0), 1, None)));
    assert!(!b.add(card(
        20,
        Assembly,
        &[(1, u64::MAX), (1, 1)],
        (2, 1),
        1,
        None
    )));
    let s = stock(&[]);
    assert_eq!(
        expand(&b, &s, &[req(PLATE, 1)], &WrongChoice).error,
        Some(PlanError::InvalidChoice)
    );
    assert_eq!(
        expand(&b, &s, &[req(ROD, 0)], &FirstMaker).error,
        Some(PlanError::InvalidRequest)
    );
    for item in [ROD, GEAR] {
        let plan = expand(&b, &s, &[req(item, u64::MAX)], &FirstMaker);
        assert_eq!(plan.error, Some(PlanError::Overflow));
        assert!(!plan.confirmable());
        assert!(plan.used.is_empty());
    }
}

#[test]
fn maker_index_honors_bindings_priority_and_stable_ids() {
    let mut b = CardBook::new();
    let mut machine = card(
        5,
        mw_vault::card::CardKind::Process,
        &[(INGOT, 1)],
        (PLATE, 1),
        1,
        None,
    );
    machine.priority = 1;
    machine.maybe.push((Amount::item(ROD, 1), 10));
    b.add(machine);
    for id in [4, 3] {
        b.add(card(id, Assembly, &[(INGOT, 1)], (PLATE, 1), 1, None));
    }
    let ids = |book: &CardBook| {
        book.makers(ITEM, PLATE)
            .into_iter()
            .map(|c| c.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&b), [3, 4]);
    assert!(b.bind(5, 100));
    assert_eq!(ids(&b), [5, 3, 4]);
    assert!(b.makers(ITEM, ROD).is_empty());
}
