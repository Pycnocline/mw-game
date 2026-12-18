mod common;

use std::collections::BTreeMap;

use common::*;
use mw_vault::card::{Amount, CardBook, CardKind};
use mw_vault::media::Medium;
use mw_vault::plan::{expand, FirstMaker};
use mw_vault::processor::{buffer_items, Processor, Shortage};

#[test]
fn expansion_uses_stock_then_cards_and_keeps_the_surplus() {
    let plan = expand(
        &book(),
        &stock(&[(PLATE, 3), (ROD, 1), (INGOT, 20)]),
        &[req(GEAR, 5)],
        &FirstMaker,
    );
    let batches: BTreeMap<_, _> = plan.steps.iter().map(|s| (s.card, s.batches)).collect();
    assert_eq!(batches, BTreeMap::from([(10, 7), (11, 5), (12, 5)]));
    assert!(plan.confirmable());
    assert_eq!(plan.used[&(ITEM, INGOT)], 12);
    assert_eq!(plan.volume, 32, "7 + 5 + 5 x 4");
}

#[test]
fn volume_decides_how_many_buffer_blocks_are_needed() {
    let b = book();
    let s = stock(&[(PLATE, 3), (ROD, 1), (INGOT, 500)]);
    let small = expand(&b, &s, &[req(GEAR, 20)], &FirstMaker);
    assert_eq!(small.volume, 137, "37 + 20 + 80");
    let steps: BTreeMap<_, _> = small.steps.iter().map(|s| (s.card, s.batches)).collect();
    assert_eq!(steps, BTreeMap::from([(10, 37), (11, 20), (12, 20)]));
    let one = Processor::from_tiers(&[1], &[1]);
    assert_eq!(one.check(137, 0), Err(Shortage::ItemBuffer { short: 73 }));
    let three = Processor::from_tiers(&[1], &[1, 1, 1]);
    assert_eq!(three.check(137, 0), Ok(()));
    assert_eq!(
        Processor::from_tiers(&[], &[1]).check(1, 0),
        Err(Shortage::NoCore)
    );
    assert_eq!(
        (buffer_items(1), buffer_items(2), buffer_items(4)),
        (64, 256, 4096)
    );
}

#[test]
fn fluid_volume_is_checked_against_fluid_buffers() {
    let mut b = CardBook::new();
    let mut c = card(30, CardKind::Process, &[], (ROD, 1), 1_000, Some(1));
    c.inputs = vec![Amount::fluid(9, 2_000)];
    b.add(c);
    let s = BTreeMap::from([((Medium::Fluid, 9u32), 100_000u64)]);
    let three = expand(&b, &s, &[req(ROD, 3)], &FirstMaker);
    assert_eq!(three.fluid_volume, 6_000);
    let p = Processor::from_tiers(&[1], &[1]);
    assert_eq!(p.check(0, 6_000), Ok(()));
    let five = expand(&b, &s, &[req(ROD, 5)], &FirstMaker);
    assert_eq!(
        p.check(0, five.fluid_volume),
        Err(Shortage::FluidBuffer { short: 2_000 })
    );
    assert_eq!(
        Processor::from_tiers(&[1], &[1, 1]).check(0, 10_000),
        Ok(())
    );
}

#[test]
fn recipe_loops_report_a_gap_and_the_loop_path() {
    let (powder, ingot) = (50, 51);
    let mut b = CardBook::new();
    b.add(card(
        1,
        CardKind::Process,
        &[(powder, 1)],
        (ingot, 1),
        1_000,
        Some(1),
    ));
    b.add(card(
        2,
        CardKind::Process,
        &[(ingot, 1)],
        (powder, 1),
        1_000,
        Some(2),
    ));
    let plan = expand(&b, &stock(&[]), &[req(ingot, 5)], &FirstMaker);
    assert_eq!(plan.missing[&(ITEM, ingot)], 5);
    assert_eq!(plan.cycles, vec![vec![ingot, powder, ingot]]);
    assert!(!plan.confirmable());
    let plan = expand(&b, &stock(&[(powder, 5)]), &[req(ingot, 5)], &FirstMaker);
    assert!(plan.confirmable() && plan.cycles.is_empty());
    assert_eq!(plan.steps.len(), 1, "the reverse card is not expanded");
}
