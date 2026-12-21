//! 洁净度样例，预期值按 circuits.md「验收样例」手算。

use mw_plant_hall::{chips_per_batch, Air, Supply};

/// 二级车间，风量等于体积（每秒 1 点），上限 99。
const SECOND: Supply = Supply {
    sealed: true,
    powered: true,
    airflow: 500,
    volume: 500,
    ceiling: 99,
};

fn run(air: &mut Air, seconds: u64, supply: Supply) {
    for _ in 0..seconds * 20 {
        air.advance(50, supply);
    }
}

#[test]
fn start_now_versus_wait() {
    let mut air = Air::at(90);
    let mut got = Vec::new();
    for _ in 0..5 {
        got.push((air.percent(), chips_per_batch(air.percent()).unwrap()));
        run(&mut air, 4, SECOND);
    }
    assert_eq!(got, [(90, 6), (94, 6), (98, 7), (99, 8), (99, 8)]);
}

#[test]
fn door_drops_and_recovers_in_twenty_seconds() {
    let mut air = Air::at(99);
    air.open_door();
    assert_eq!((air.percent(), chips_per_batch(air.percent())), (70, None));
    run(&mut air, 19, SECOND);
    assert_eq!(chips_per_batch(air.percent()), None);
    run(&mut air, 1, SECOND);
    assert_eq!(
        (air.percent(), chips_per_batch(air.percent())),
        (90, Some(6))
    );
}

#[test]
fn airflow_ratio_sets_rate_and_steps_do_not_matter() {
    let half = Supply {
        airflow: 250,
        ..SECOND
    };
    let mut air = Air::at(10);
    air.advance(20_000, half);
    assert_eq!(air.percent(), 20);
    let mut sliced = Air::at(10);
    for _ in 0..20_000 {
        sliced.advance(1, half);
    }
    assert_eq!(sliced, air);
    let flood = Supply {
        airflow: 50_000,
        ..SECOND
    };
    air.advance(1_000, flood);
    assert_eq!(air.percent(), 24);
}

#[test]
fn power_loss_open_door_and_weaker_filters() {
    let mut air = Air::at(99);
    let open = Supply {
        sealed: false,
        ..SECOND
    };
    let dark = Supply {
        powered: false,
        ..SECOND
    };
    air.advance(5_000, dark);
    assert_eq!(air.percent(), 94);
    air.advance(5_000, open);
    assert_eq!(air.percent(), 94);
    let first = Supply {
        ceiling: 80,
        ..SECOND
    };
    air.advance(60_000, first);
    assert_eq!(air.percent(), 80);
}
