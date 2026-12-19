//! 设计文档“验收样例”的逐条复现，加上多设备、恢复和存档。

use mw_fluidfield::{cycle, Field, FieldId, Ledger, LedgerSave, CYCLE_MS, RECOVER_MS};
use mw_save::Persist;

fn field() -> Field {
    Field {
        id: FieldId { x: 3, z: -2 },
        fluid: "crude_oil".into(),
        reserve: 10_000,
        rate: 100,
    }
}

#[test]
fn single_pump_decays_then_holds() {
    let (f, mut l) = (field(), Ledger::new());
    assert_eq!(l.draw(&f), 100);
    assert_eq!(l.reserve(&f), 9_900);
    assert_eq!(l.draw(&f), 99);
    assert_eq!(l.reserve(&f), 9_801);
    assert_eq!(l.draw(&f), 98);
    assert_eq!(l.reserve(&f), 9_703);
}

#[test]
fn sustained_from_cycle_159() {
    let (f, mut l) = (field(), Ledger::new());
    for _ in 0..157 {
        l.draw(&f);
    }
    assert_eq!(l.reserve(&f), 2_102);
    assert_eq!(l.cycles_until_sustained(&f), 1);
    assert_eq!(l.draw(&f), 21);
    assert_eq!(l.reserve(&f), 2_081);
    assert!(l.peek(&f).sustained);
    for _ in 0..50 {
        assert_eq!(l.draw(&f), 20);
        assert_eq!(l.reserve(&f), 2_081);
    }
}

#[test]
fn two_pumps_settle_in_order() {
    let (f, mut l) = (field(), Ledger::new());
    assert_eq!(l.draw(&f), 100);
    assert_eq!(l.draw(&f), 99);
    assert_eq!(l.reserve(&f), 9_801);
}

#[test]
fn idle_recovery_matches_example() {
    let (f, mut l) = (field(), Ledger::new());
    for _ in 0..170 {
        l.draw(&f);
    }
    assert_eq!(l.reserve(&f), 2_081);
    l.advance(6_000_000);
    assert_eq!(l.reserve(&f), 3_081);
    assert_eq!(l.draw(&f), 30);
    assert_eq!(l.reserve(&f), 3_051);
}

#[test]
fn recovery_carries_fraction_and_caps() {
    // R0 = 1,050：每 600 s 恢复 10.5，两次共 21。
    let f = Field {
        id: FieldId { x: 0, z: 0 },
        fluid: "water".into(),
        reserve: 1_050,
        rate: 100,
    };
    let mut l = Ledger::new();
    l.draw(&f);
    let after = l.reserve(&f);
    l.advance(RECOVER_MS * 2);
    assert_eq!(l.reserve(&f), after + 21);
    l.advance(RECOVER_MS * 10_000);
    assert_eq!(l.reserve(&f), 1_050);
}

#[test]
fn partial_idle_time_accumulates_and_drawing_resets_it() {
    let (f, mut l) = (field(), Ledger::new());
    l.draw(&f);
    l.advance(RECOVER_MS - 1);
    assert_eq!(l.reserve(&f), 9_900);
    l.advance(1);
    assert_eq!(l.reserve(&f), 10_000);
    l.draw(&f);
    l.advance(RECOVER_MS - CYCLE_MS);
    l.draw(&f);
    l.advance(RECOVER_MS - 1);
    assert_eq!(l.reserve(&f), 9_801);
}

#[test]
fn small_field_never_stalls() {
    let f = Field {
        id: FieldId { x: 1, z: 1 },
        fluid: "light_gas".into(),
        reserve: 5,
        rate: 5,
    };
    let mut r = f.reserve;
    for _ in 0..20 {
        let c = cycle(&f, r);
        assert!(c.out >= 1);
        r = c.reserve;
    }
}

#[test]
fn save_roundtrip_keeps_drawn_fields_only() {
    let (f, mut l) = (field(), Ledger::new());
    for _ in 0..40 {
        l.draw(&f);
    }
    l.advance(1234);
    let bytes = LedgerSave(&mut l).save_state();
    let mut back = Ledger::new();
    LedgerSave(&mut back).load_state(&bytes).unwrap();
    assert_eq!(back, l);
    assert!(LedgerSave(&mut Ledger::new())
        .load_state(&bytes[..bytes.len() - 3])
        .is_err());
}

#[test]
fn split_and_merge_keep_ledger_bytes_for_any_partition() {
    let mut l = Ledger::new();
    for i in 0..40i64 {
        let f = Field {
            id: FieldId {
                x: i * 7 - 90,
                z: 55 - i * 3,
            },
            fluid: "water".into(),
            reserve: 1000 + i as u32,
            rate: 100,
        };
        for _ in 0..(i % 5) {
            l.draw(&f);
        }
    }
    l.advance(RECOVER_MS * 3);
    for shift in [0, 2, 5, 8] {
        let parts = l.split_by(|id| (id.x >> shift, id.z >> shift));
        let total: usize = parts.values().map(Ledger::tracked_count).sum();
        assert_eq!(total, l.tracked_count());
        let merged = Ledger::merged(parts.values());
        assert_eq!(merged.to_bytes(), l.to_bytes(), "shift {shift}");
        let reversed = Ledger::merged(parts.values().rev());
        assert_eq!(reversed.to_bytes(), l.to_bytes());
    }
}
