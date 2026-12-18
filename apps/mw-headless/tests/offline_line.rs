//! 固定电网与真实加工规则逐步、整周期、预算分段、读档后的库存和交期对照。
use mw_mod_machine::{
    AllocStrategy, MachineDiag, MachineModule, MachineSnapshot, RecipeSpec, MACHINE_ID,
};
use mw_mod_power::{PowerModule, PowerSnapshot, Strategy, POWER_ID};
use mw_mod_settle::{
    catch_up_world, Policy, RuntimeSteady, SettleModule, SettleSnapshot, SETTLE_ID,
};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn empty(threads: usize, tick_ms: u32, outputs: u32) -> World {
    let mut set = ModuleSet::new();
    set.add(PowerModule::new(Strategy::Flow))
        .add(MachineModule::new(
            AllocStrategy::Flow,
            vec![RecipeSpec {
                id: 1,
                name: "base:stamp_copper_plate".into(),
                min_tier: 1,
                inputs: vec![(1, 2)],
                outputs: vec![(2, outputs)],
                duration_ms: 1_000,
                power: 20,
            }],
        ))
        .add(SettleModule::default());
    set.build(WorldConfig {
        seed: 1,
        threads,
        tick_ms,
    })
    .unwrap()
}

fn submit(w: &mut World, id: &str, op: u64, payload: &str) -> RawCmd {
    let cmd = RawCmd {
        player: 1,
        op,
        expected_revision: w.revision(id).unwrap(),
        target: id.into(),
        payload: payload.as_bytes().to_vec(),
    };
    w.submit(cmd.clone()).unwrap();
    cmd
}

fn line(threads: usize, tick_ms: u32, stock: u32, outputs: u32) -> (World, RawCmd) {
    let mut w = empty(threads, tick_ms, outputs);
    submit(&mut w, POWER_ID, 1, "supply 0 20");
    submit(&mut w, POWER_ID, 2, "demand 0 20");
    submit(&mut w, MACHINE_ID, 3, "place_machine 1 2 3 1 1 200");
    submit(&mut w, MACHINE_ID, 4, &format!("insert 1 2 3 1 {stock}"));
    let order = submit(&mut w, MACHINE_ID, 5, "order 1 2 3 1 60");
    w.step().unwrap();
    (w, order)
}

fn diag(w: &World) -> &MachineDiag {
    &w.snapshot_of::<MachineSnapshot>(MACHINE_ID)
        .unwrap()
        .1
        .machines[0]
}

fn equal(a: &World, b: &World) {
    assert_eq!(a.now_ms(), b.now_ms());
    assert_eq!(
        a.snapshot::<MachineSnapshot>(),
        b.snapshot::<MachineSnapshot>()
    );
    assert_eq!(a.snapshot::<PowerSnapshot>(), b.snapshot::<PowerSnapshot>());
    assert_eq!(
        a.snapshot::<SettleSnapshot>(),
        b.snapshot::<SettleSnapshot>()
    );
    assert_eq!(a.next_wake_ms(), b.next_wake_ms());
    assert_eq!(a.digest(), b.digest());
}

fn finish(w: &mut World, to: u64) {
    let out = catch_up_world(w, Policy::default(), 0, to, 10_000, RuntimeSteady).unwrap();
    assert!(out.progress.done);
    assert_eq!(out.progress.reached_ms, to);
}

#[test]
fn actual_inventory_eta_energy_and_revisions_survive_jump_restart_and_order_retry() {
    for (threads, tick) in [(1, 20), (2, 50), (4, 100), (8, 50)] {
        let (mut exact, _) = line(1, tick, 120, 1);
        let (mut jumps, order) = line(threads, tick, 120, 1);
        let target = 25_500;
        let partial =
            catch_up_world(&mut jumps, Policy::default(), 0, target, 1, RuntimeSteady).unwrap();
        assert_eq!((partial.steady_jumps, partial.progress.steps), (1, 1));
        assert!(!partial.progress.done);
        assert_eq!(partial.progress.reached_ms, 25_000 + u64::from(tick));
        exact.advance(25_000).unwrap();
        equal(&exact, &jumps);
        let mut store = MemoryStore::default();
        jumps.save(&mut store).unwrap();
        let mut resumed = empty(threads, tick, 1);
        resumed.load(&mut store).unwrap();
        resumed.submit(order).unwrap();
        equal(&exact, &resumed);
        finish(&mut resumed, target);
        exact.advance(target - exact.now_ms()).unwrap();
        equal(&exact, &resumed);
        let d = diag(&resumed);
        assert_eq!(
            (
                d.input_total,
                d.output_total,
                d.running_batches,
                d.remaining_batches
            ),
            (68, 25, 1, 34)
        );
        assert_eq!(
            (d.progress_ms, d.eta_ms, d.energy_used),
            (Some(500), Some(60_000), 510_000)
        );
        finish(&mut resumed, 60_000);
        finish(&mut resumed, 60_000);
        exact.advance(60_000 - target).unwrap();
        equal(&exact, &resumed);
        let d = diag(&resumed);
        assert_eq!(
            (d.input_total, d.output_total, d.progress_ms, d.eta_ms),
            (0, 60, None, None)
        );
    }
}

#[test]
fn outage_and_recovery_preserve_partial_work_and_delay_due_date() {
    let (mut w, _) = line(2, 50, 120, 1);
    finish(&mut w, 2_350);
    submit(&mut w, POWER_ID, 6, "supply 0 0");
    assert!(w.steady_span().is_none());
    let paused = catch_up_world(&mut w, Policy::default(), 0, 3_350, 20, RuntimeSteady).unwrap();
    assert_eq!((paused.steady_jumps, paused.progress.steps), (0, 20));
    assert_eq!((diag(&w).progress_ms, diag(&w).eta_ms), (Some(350), None));
    submit(&mut w, POWER_ID, 7, "supply 0 20");
    finish(&mut w, 4_500);
    assert_eq!(
        (diag(&w).progress_ms, diag(&w).eta_ms),
        (Some(500), Some(61_000))
    );
}

#[test]
fn stop_at_reservation_input_and_timer_boundaries() {
    for (stock, output, limit) in [(10, 1, 4), (120, 5, 39)] {
        let (mut w, _) = line(2, 50, stock, output);
        let (mut exact, _) = line(1, 50, stock, output);
        assert_eq!(diag(&w).eta_ms, None);
        assert_eq!(w.steady_span().unwrap().max_cycles, limit);
        let before = w.digest();
        assert!(!w.skip_steady((limit + 1) * 1_000));
        assert_eq!(w.digest(), before);
        submit(&mut w, SETTLE_ID, 6, "schedule 7 3050");
        submit(&mut exact, SETTLE_ID, 6, "schedule 7 3050");
        w.step().unwrap();
        assert_eq!(w.steady_span().unwrap().max_cycles, 2);
        finish(&mut w, 42_000);
        exact.advance(41_950).unwrap();
        equal(&w, &exact);
        assert_eq!(w.snapshot::<SettleSnapshot>().unwrap().1.due_dispatched, 1);
        assert_eq!(diag(&w).output_total, (limit + 1) * u64::from(output));
        assert_eq!(diag(&w).running_batches, 0);
    }
}
