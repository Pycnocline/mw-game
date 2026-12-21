use super::entry;
use mw_machine::industry_misc_later::signal::*;

#[test]
fn timed_switch_cycles_on_then_off() {
    // 3,000 ms on then 2,000 ms off, from game time 0.
    let s = SignalSwitch::timed(3_000, 2_000).unwrap();
    let got: Vec<bool> = [0u64, 2_999, 3_000, 4_999, 5_000, 7_999, 8_000]
        .iter()
        .map(|t| s.output(*t))
        .collect();
    assert_eq!(got, [true, true, false, false, true, true, false]);
    assert!(SignalSwitch::timed(0, 5).is_none() && SignalSwitch::timed(5, 0).is_none());
    assert!(SignalSwitch::Manual(true).output(123_456));
    assert!(!SignalSwitch::Manual(false).output(0));
    let e = entry("base:signal_switch");
    assert_eq!(e["fields"]["modes"], serde_json::json!(["manual", "timed"]));
}

#[test]
fn sensor_fires_strictly_above_or_below() {
    let above = StockSensor {
        setpoint: 100,
        compare: Compare::Above,
    };
    assert!(!above.signal(100) && above.signal(101) && !above.signal(0));
    let below = StockSensor {
        setpoint: 100,
        compare: Compare::Below,
    };
    assert!(below.signal(99) && !below.signal(100) && !below.signal(500));
    assert_eq!(
        entry("base:sensor_stock")["fields"]["fires"],
        serde_json::json!(["above", "below"])
    );
}

#[test]
fn signal_port_lights_one_line_and_stops_on_an_off_switch() {
    let mut port = PortSignal::default();
    for own in StructState::ALL {
        // Exactly one of the four lines is lit, the one of its own state.
        let lit: Vec<bool> = StructState::ALL.iter().map(|l| port.lit(own, *l)).collect();
        assert_eq!(lit.iter().filter(|b| **b).count(), 1);
        assert!(port.lit(own, own));
    }
    port.receive(true);
    assert_eq!(port.effective(StructState::Full), StructState::Full);
    port.receive(false);
    assert_eq!(port.effective(StructState::Running), StructState::Stopped);
    assert_eq!(port.effective(StructState::Full), StructState::Stopped);
    assert!(port.lit(StructState::Running, StructState::Stopped));
    port.receive(true);
    assert_eq!(port.effective(StructState::Running), StructState::Running);
    assert_eq!(
        entry("base:port_signal")["fields"]["sends"],
        serde_json::json!(["running", "missing_material", "full", "stopped"])
    );
}
