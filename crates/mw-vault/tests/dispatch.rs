//! 加工卡接机器的整条路：送料、收回、存档往返、撤单，任何时刻原料和产物不多不少。

use std::collections::BTreeMap;

use mw_vault::card::{Amount, Card, CardBook, CardKind, MachineId};
use mw_vault::codec::{decode_card, encode_card, Names};
use mw_vault::dispatch::{Dispatch, Endpoints};
use mw_vault::engine::{Engine, Stall};
use mw_vault::job::State;
use mw_vault::media::{Limits, Medium, Store};
use mw_vault::plan::{FirstMaker, Request};
use mw_vault::processor::Processor;
use mw_vault::vault::Vault;

const ORE: u32 = 1;
const INGOT: u32 = 2;
const MACHINE: MachineId = 7;

struct Plain;

impl Names for Plain {
    fn name(&self, _: Medium, key: u32) -> Option<String> {
        Some(key.to_string())
    }
    fn key(&self, _: Medium, name: &str) -> Option<u32> {
        name.parse().ok()
    }
}

/// 一台手动推进的机器：吃进 2 矿，测试决定什么时候出锭。
#[derive(Default)]
struct Bench {
    input: BTreeMap<u32, u64>,
    output: u64,
    broken: bool,
}

impl Endpoints for Bench {
    fn exists(&self, _: MachineId) -> bool {
        !self.broken
    }
    fn feed(&mut self, _: MachineId, inputs: &[Amount]) -> Result<(), Stall> {
        if self.broken || !self.input.is_empty() {
            return Err(Stall::OutputFull);
        }
        self.input.extend(inputs.iter().map(|a| (a.key, a.qty)));
        Ok(())
    }
    fn collect(&mut self, _: MachineId, want: Amount) -> u64 {
        let n = self.output.min(want.qty);
        self.output -= n;
        n
    }
    fn stalled(&self, _: MachineId) -> Option<Stall> {
        None
    }
}

impl Bench {
    fn work(&mut self) {
        if self.input.remove(&ORE).is_some() {
            self.output += 3;
        }
    }
}

fn card() -> Card {
    Card {
        id: 1,
        kind: CardKind::Process,
        priority: 0,
        inputs: vec![Amount::item(ORE, 2)],
        outputs: vec![Amount::item(INGOT, 3)],
        duration_ms: 10,
        machine: Some(MACHINE),
        maybe: Vec::new(),
    }
}

fn setup(ore: u64) -> (Engine, Vault) {
    let mut book = CardBook::new();
    assert!(book.add(card()));
    let mut engine = Engine::new(book);
    engine.wait_for_machines();
    let mut vault = Vault::new();
    let limits = Limits {
        kinds: 8,
        total: 1_000,
    };
    vault.add_disk(1, Store::new(Medium::Item, limits));
    vault.insert(Medium::Item, ORE, ore);
    (engine, vault)
}

fn order(engine: &mut Engine, vault: &mut Vault, qty: u64) -> u64 {
    let cpu = Processor {
        parallel: 2,
        item_buffer: u64::MAX,
        fluid_buffer: u64::MAX,
    };
    let want = [Request {
        medium: Medium::Item,
        key: INGOT,
        qty,
    }];
    engine.submit(1, vault, &want, &FirstMaker, cpu).unwrap()
}

#[test]
fn a_card_survives_its_round_trip() {
    let bytes = encode_card(&card(), &Plain).unwrap();
    let back = decode_card(&bytes, &Plain).unwrap();
    assert_eq!(back.inputs, card().inputs);
    assert_eq!(back.outputs, card().outputs);
    assert_eq!(back.machine, Some(MACHINE));
    assert!(decode_card(&bytes[..bytes.len() - 1], &Plain).is_err());
}

#[test]
fn nothing_is_made_until_the_machine_hands_it_back_even_across_a_save() {
    let (mut engine, mut vault) = setup(4);
    let job = order(&mut engine, &mut vault, 6);
    let mut d = Dispatch::default();
    let mut bench = Bench::default();
    engine.advance(1_000, &mut vault);
    d.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(bench.input[&ORE], 2);
    assert_eq!(vault.total(Medium::Item, INGOT), 0);

    // 读档后不会重送已经进了机器的那批。
    let saved = engine.save(&Plain).unwrap();
    let mut engine = Engine::load(engine.book.clone(), &saved, &Plain).unwrap();
    engine.wait_for_machines();
    let mut d = Dispatch::load(&d.save()).unwrap();
    d.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(bench.input[&ORE], 2);

    for _ in 0..4 {
        bench.work();
        engine.advance(engine.now_ms() + 100, &mut vault);
        d.tick(&mut engine, &mut bench, &mut vault);
    }
    assert_eq!(engine.job(job).unwrap().state, State::Done);
    assert_eq!(vault.total(Medium::Item, INGOT), 6);
    assert_eq!(vault.total(Medium::Item, ORE), 0);
    assert!(bench.input.is_empty() && bench.output == 0);
}

#[test]
fn cancel_refunds_what_never_reached_a_machine_and_keeps_collecting_the_rest() {
    let (mut engine, mut vault) = setup(4);
    let job = order(&mut engine, &mut vault, 6);
    let mut d = Dispatch::default();
    let mut bench = Bench::default();
    d.tick(&mut engine, &mut bench, &mut vault);
    assert!(engine.cancel(job, &mut vault));
    // 第二批没发出，它的 2 矿立即回库；机器里的那批照常收回。
    assert_eq!(vault.total(Medium::Item, ORE), 2);
    bench.work();
    d.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(vault.total(Medium::Item, INGOT), 3);
    assert_eq!(engine.flights().count(), 0);
}

#[test]
fn a_batch_the_machine_refuses_is_refunded_on_cancel() {
    let (mut engine, mut vault) = setup(2);
    let job = order(&mut engine, &mut vault, 3);
    let mut d = Dispatch::default();
    let mut bench = Bench {
        broken: true,
        ..Bench::default()
    };
    d.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(
        d.trouble(&engine, &bench, job),
        Some((MACHINE, Stall::OutputFull))
    );
    engine.cancel(job, &mut vault);
    assert_eq!(vault.total(Medium::Item, ORE), 0, "还在引擎手里");
    d.tick(&mut engine, &mut bench, &mut vault);
    assert_eq!(vault.total(Medium::Item, ORE), 2);
}
