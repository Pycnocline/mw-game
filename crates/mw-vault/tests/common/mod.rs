//! Shared fixtures: a gear chain with a press and a rod mill.
#![allow(dead_code)]
use std::collections::BTreeMap;

use mw_vault::card::{Amount, Card, CardBook, CardKind};
use mw_vault::media::{Medium, Store};
use mw_vault::plan::Request;
use mw_vault::processor::Processor;
use mw_vault::vault::Vault;

pub const ITEM: Medium = Medium::Item;
pub const INGOT: u32 = 1;
pub const PLATE: u32 = 2;
pub const ROD: u32 = 3;
pub const GEAR: u32 = 4;

pub fn card(
    id: u32,
    kind: CardKind,
    inputs: &[(u32, u64)],
    out: (u32, u64),
    ms: u64,
    machine: Option<u32>,
) -> Card {
    Card {
        id,
        kind,
        priority: 0,
        inputs: inputs.iter().map(|&(k, n)| Amount::item(k, n)).collect(),
        outputs: vec![Amount::item(out.0, out.1)],
        duration_ms: ms,
        machine,
        maybe: Vec::new(),
    }
}

/// Gear = 2 plates + 2 rods; plate = 1 ingot (press, 2 s); 2 rods = 1 ingot (rod mill, 3 s).
pub fn book() -> CardBook {
    let mut b = CardBook::new();
    b.add(card(
        10,
        CardKind::Process,
        &[(INGOT, 1)],
        (PLATE, 1),
        2_000,
        Some(100),
    ));
    b.add(card(
        11,
        CardKind::Process,
        &[(INGOT, 1)],
        (ROD, 2),
        3_000,
        Some(101),
    ));
    b.add(card(
        12,
        CardKind::Assembly,
        &[(PLATE, 2), (ROD, 2)],
        (GEAR, 1),
        1_000,
        None,
    ));
    b
}

pub fn stock(items: &[(u32, u64)]) -> BTreeMap<(Medium, u32), u64> {
    items.iter().map(|&(k, n)| ((ITEM, k), n)).collect()
}

pub fn req(key: u32, qty: u64) -> Request {
    Request {
        medium: ITEM,
        key,
        qty,
    }
}

pub fn vault_with(items: &[(u32, u64)]) -> Vault {
    let mut v = Vault::new();
    v.add_disk(1, Store::disk(ITEM, 4).unwrap());
    for &(k, n) in items {
        v.insert(ITEM, k, n);
    }
    v
}

pub fn big() -> Processor {
    Processor::from_tiers(&[4], &[4])
}

pub fn two_cards() -> Vec<Request> {
    vec![req(PLATE, 2), req(ROD, 4)]
}
