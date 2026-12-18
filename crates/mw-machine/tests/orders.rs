use mw_core::{Order, Recipe};
use mw_industry::Line;
use mw_machine::orders::Factory;

#[test]
fn uninterrupted_order_agrees_with_the_reference_line() {
    let mut line = Line::new(
        Order {
            units: 10_000,
            batch_units: 100,
        },
        Recipe {
            press_batch_ms: 10_000,
            transport_ms: 15_000,
            assembly_batch_ms: 12_000,
        },
        true,
    )
    .unwrap();
    let mut plant = Factory::default();
    plant.command("order", 10_000).unwrap();
    let mut last = 0;
    for now in [
        0, 10_000, 25_000, 37_000, 300_000, 385_000, 1_000_000, 1_224_999, 1_225_000, 1_300_000,
    ] {
        line.advance_to(now, None).unwrap();
        plant.command("advance", (now - last) as u32).unwrap();
        last = now;
        let expected = line.snapshot();
        let v = plant.view();
        assert_eq!(v["orders"][0]["eta_ms"], 1_225_000);
        assert_eq!(v["pressing"], expected.pressing);
        assert_eq!(v["press_progress_ms"], expected.press_progress_ms);
        assert_eq!(v["in_transit"], expected.in_transit);
        assert_eq!(v["waiting"], expected.waiting);
        assert_eq!(v["assembling"], expected.assembling);
        assert_eq!(v["stock"], expected.delivered);
    }
    assert_eq!(plant.view()["orders"][0]["status"], "complete");
}

#[test]
fn power_commands_at_completion_precede_the_next_start() {
    let mut f = Factory::default();
    f.command("order", 10_000).unwrap();
    f.command_group(300_000, &[("links", 31), ("links", 30)])
        .unwrap();
    let v = f.view();
    assert_eq!(v["pressing"], 0);
    assert_eq!(v["raw"], 17_000);
    assert_eq!(v["reserved"], 7_000);
    assert_eq!(v["stock"], 2_200);
    assert_eq!(v["orders"][0]["blocked_reason"], "press_power_off");
    assert!(v["orders"][0]["eta_ms"].is_null());
    f.command_group(90_000, &[("links", 30), ("links", 31)])
        .unwrap();
    assert_eq!(f.view()["pressing"], 100);
    assert_eq!(f.view()["orders"][0]["eta_ms"], 1_255_000);
}

#[test]
fn orders_wait_for_the_entire_reservation_and_grouped_commands_are_atomic() {
    let mut f = Factory::default();
    f.command_group(0, &[("order", 16_000), ("order", 16_000), ("links", 30)])
        .unwrap();
    let v = f.view();
    assert_eq!(v["raw"], 20_000);
    assert_eq!(v["reserved"], 16_000);
    assert_eq!(v["available"], 4_000);
    assert_eq!(v["orders"][1]["shortage"], 12_000);
    assert_eq!(v["orders"][1]["blocked_reason"], "raw_shortage");
    let before = f.save();
    assert!(f
        .command_group(45_000, &[("cancel", 1), ("supply", 20_000)])
        .is_err());
    assert_eq!(f.save(), before);
    f.command("cancel", 1).unwrap();
    let after = f.save();
    f.command("cancel", 1).unwrap();
    assert_eq!(f.save(), after);
    assert_eq!(f.view()["orders"][1]["reserved"], 16_000);
    f.command("links", 31).unwrap();
    assert_eq!(f.view()["reserved"], 15_900);
}

#[test]
fn cancelling_keeps_started_goods_and_never_refunds_consumed_inputs() {
    let mut f = Factory::default();
    f.command("order", 400).unwrap();
    f.command("advance", 15_000).unwrap();
    f.command("cancel", 1).unwrap();
    f.command("cancel", 1).unwrap();
    f.command("order", 100).unwrap();
    let prediction = f.view();
    assert_eq!(prediction["reserved"], 100);
    assert_eq!(prediction["orders"][1]["eta_ms"], 61_000);
    f.command("advance", 100_000).unwrap();
    let v = f.view();
    assert_eq!(v["stock"], 300);
    assert_eq!(v["raw"], 19_700);
    assert_eq!(v["orders"][0]["delivered"], 0);
    assert_eq!(v["orders"][0]["status"], "cancelled");
    assert_eq!(v["orders"][1]["delivered"], 100);
    f.command("collect", 0).unwrap();
    f.command("collect", 0).unwrap();
    assert_eq!(f.view()["collected"], 300);
    assert_eq!(Factory::restore(&f.save()).unwrap(), f);
}

#[test]
fn full_storage_holds_finished_goods_until_a_whole_batch_fits() {
    let mut f = Factory::default();
    f.command("order", 10_100).unwrap();
    f.command("advance", 1_250_000).unwrap();
    let v = f.view();
    assert_eq!(v["orders"][0]["blocked_reason"], "warehouse_full");
    assert_eq!(v["assembly_progress_ms"], 12_000);
    assert_eq!(v["stock"], 10_000);
    let mut restored = Factory::restore(&f.save()).unwrap();
    restored.command("collect", 99).unwrap();
    assert_eq!(restored.view()["stock"], 9_901);
    restored.command("collect", 1).unwrap();
    restored.command("advance", 0).unwrap();
    let v = restored.view();
    assert_eq!(v["stock"], 10_000);
    assert_eq!(v["collected"], 100);
    assert_eq!(v["orders"][0]["eta_ms"], 1_250_000);
    assert_eq!(v["orders"][0]["delivered"], 10_100);
}

#[test]
fn removing_and_reconnecting_links_preserves_both_clocks_and_ownership() {
    let mut f = Factory::default();
    f.command("order", 200).unwrap();
    f.command("advance", 15_000).unwrap();
    f.command("links", 26).unwrap(); // Press and first pipe offline.
    f.command("advance", 60_000).unwrap();
    let v = f.view();
    assert_eq!(v["press_progress_ms"], 5_000);
    assert_eq!(v["transit_progress_ms"][0], 5_000);
    assert_eq!(v["blocked_reason"], "pipe_broken");
    let saved = f.save();
    let mut restored = Factory::restore(&saved).unwrap();
    assert_eq!(restored.save(), saved);
    for run in [&mut f, &mut restored] {
        run.command("links", 31).unwrap();
        assert_eq!(run.view()["orders"][0]["eta_ms"], 109_000);
        run.command("advance", 15_000).unwrap();
        run.command("links", 29).unwrap(); // Assembly power lost.
        run.command("advance", 10_000).unwrap();
        assert_eq!(run.view()["assembly_progress_ms"], 5_000);
        assert_eq!(run.view()["blocked_reason"], "assembly_power_off");
        run.command("links", 23).unwrap(); // Output pipe removed.
        run.command("advance", 8_000).unwrap();
        assert_eq!(run.view()["stock"], 0);
        assert_eq!(run.view()["blocked_reason"], "output_broken");
        run.command("links", 15).unwrap(); // Store removed.
        assert_eq!(run.view()["blocked_reason"], "warehouse_missing");
        assert!(run.command("collect", 0).is_err());
        run.command("links", 31).unwrap();
        assert_eq!(run.view()["stock"], 100);
        run.command("links", 31).unwrap();
        run.command("advance", 12_000).unwrap();
        assert_eq!(run.view()["stock"], 200);
    }
    assert_eq!(f, restored);
}

#[test]
fn replenishment_can_unlock_a_waiting_order_and_replay_is_partition_invariant() {
    let mut anytime = Factory::default();
    anytime.command("order", 20_100).unwrap();
    assert_eq!(anytime.view()["orders"][0]["shortage"], 100);
    anytime.command("supply", 100).unwrap();
    let mut split = anytime.clone();
    anytime.command("advance", 4_000_000).unwrap();
    for _ in 0..400 {
        split.command("advance", 10_000).unwrap();
    }
    assert_eq!(anytime, split);
    assert_eq!(split.view()["stock"], 10_000);
    assert_eq!(split.view()["waiting"], 3_200);
    split.command("collect", 0).unwrap();
    split.command("advance", 4_000_000).unwrap();
    split.command("collect", 0).unwrap();
    split.command("advance", 4_000_000).unwrap();
    assert_eq!(split.view()["collected"], 20_000);
    assert_eq!(split.view()["stock"], 100);
}

#[test]
fn invalid_commands_and_corrupt_saves_cannot_change_the_line() {
    let mut f = Factory::default();
    f.command("order", 500).unwrap();
    f.command("advance", 17_000).unwrap();
    let old = f.save();
    for (verb, n) in [
        ("order", 0),
        ("order", 101),
        ("cancel", 0),
        ("links", 32),
        ("supply", u32::MAX),
        ("collect", 1),
        ("unknown", 1),
    ] {
        assert!(f.command(verb, n).is_err());
    }
    assert_eq!(f.save(), old);
    for path in [
        "/version",
        "/raw",
        "/stock",
        "/orders/0/reserved",
        "/press/ticket",
        "/transit/0/progress",
        "/links",
        "/now_ms",
    ] {
        let mut data: serde_json::Value = serde_json::from_str(&old).unwrap();
        *data.pointer_mut(path).unwrap() = serde_json::json!(u64::MAX);
        assert!(Factory::restore(&data.to_string()).is_err(), "{path}");
    }
    let mut data: serde_json::Value = serde_json::from_str(&old).unwrap();
    data["stock"] = serde_json::json!(100);
    assert!(Factory::restore(&data.to_string()).is_err());
}

#[test]
fn earlier_waiters_have_priority_over_smaller_orders() {
    let mut f = Factory::default();
    f.command_group(0, &[("order", 21_000), ("order", 500)])
        .unwrap();
    let before = f.view();
    assert_eq!(before["orders"][0]["shortage"], 1_000);
    assert_eq!(before["orders"][1]["shortage"], 500);
    assert_eq!(before["reserved"], 0);
    f.command("cancel", 1).unwrap();
    let after = f.view();
    assert_eq!(after["orders"][1]["shortage"], 0);
    assert_eq!(after["orders"][1]["reserved"], 400);
    assert_eq!(after["pressing"], 100);
}

#[test]
fn partitioning_and_reopening_never_change_a_command_trace() {
    let mut seed = 17u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    let mut original = Factory::default();
    let mut reopened = original.clone();
    for i in 0..400 {
        let dt = random() % 120_000;
        let first = random() % (dt + 1);
        let action = match random() % 8 {
            0 => ("order", 100 * (random() % 50 + 1)),
            1 => ("cancel", random() % 30 + 1),
            2 => ("collect", 0),
            3 => ("supply", random() % 9_999 + 1),
            4 => ("links", random() % 32),
            _ => ("links", 31),
        };
        original.command("advance", dt).unwrap();
        reopened.command("advance", first).unwrap();
        reopened = Factory::restore(&reopened.save()).unwrap();
        reopened.command("advance", dt - first).unwrap();
        assert_eq!(
            original.command(action.0, action.1),
            reopened.command(action.0, action.1)
        );
        assert_eq!(original, reopened, "trace step {i}");
    }
}
