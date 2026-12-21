//! 存档往返后继续推进与不存档一致；撤销厂房时实物不丢。

use mw_machine::{FluidIo, Mode, Recipe};
use mw_plant_line::{Conditions, Line, Port, Res};

fn recipe() -> Recipe {
    Recipe {
        id: 7,
        min_tier: 1,
        inputs: vec![(1, 2)],
        outputs: vec![(2, 1)],
        fluids: FluidIo::default(),
        modes: vec![Mode {
            duration_ms: 400,
            power: 2,
        }],
    }
}

fn built() -> (Line, Conditions) {
    let mut line = Line::new(Port { per_second: 30 }, Port { per_second: 3 }, 16);
    let mut conditions = Conditions {
        power: 6,
        ..Conditions::default()
    };
    for x in 0..5 {
        let id = line.add_device([x, 0, 0], "etch", &recipe(), 0).unwrap();
        conditions.open.insert(id, vec![]);
    }
    (line, conditions)
}

#[test]
fn round_trip_continues_identically() {
    let (mut line, conditions) = built();
    line.offer(Res::Item(1), 41);
    line.advance(1_234, &conditions);
    let (mut loaded, _) = built();
    loaded.restore(&line.save()).unwrap();
    assert_eq!(loaded.ledger, line.ledger);
    line.advance(5_000, &conditions);
    loaded.advance(5_000, &conditions);
    assert_eq!(loaded.save(), line.save());
    assert!(loaded.restore(&[9]).is_err());
    assert_eq!(loaded.save(), line.save());
}

#[test]
fn dismantle_returns_every_lot_once() {
    let (mut line, conditions) = built();
    line.offer(Res::Item(1), 40);
    line.advance(2_000, &conditions);
    let got = line.dismantle();
    // 40 份原料：每件成品对应 2 份投料。
    let raw = got.get(&Res::Item(1)).copied().unwrap_or(0);
    let made = got.get(&Res::Item(2)).copied().unwrap_or(0);
    assert_eq!(raw + 2 * made, 40);
}
