//! 加工机器、熔炉与冷却架接线契约测试。

use mw_mod_machine::{AllocStrategy, MachineModule, MachineSnapshot, RecipeSpec, MACHINE_ID};
use mw_runtime::{ModuleSet, RawCmd, System, WorldConfig};
use mw_world::BlockPos;

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 42,
        tick_ms: 50,
        threads,
    }
}

fn stamp_recipe() -> RecipeSpec {
    RecipeSpec {
        id: 1,
        name: "base:stamp_copper_plate".into(),
        min_tier: 1,
        inputs: vec![(1, 2)],
        outputs: vec![(2, 1)],
        duration_ms: 1_000,
        power: 20,
    }
}

fn module(strategy: AllocStrategy) -> MachineModule {
    MachineModule::new(strategy, vec![stamp_recipe()])
}

fn cmd(target: &str, op: u64, rev: u64, payload: &str) -> RawCmd {
    RawCmd {
        target: target.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.as_bytes().to_vec(),
    }
}

fn snap(w: &mw_runtime::World) -> (u64, MachineSnapshot) {
    let (rev, s) = w.snapshot::<MachineSnapshot>().unwrap();
    (rev, s.clone())
}

#[test]
fn machines_furnaces_racks_diagnostics_and_command_idempotency() {
    let mut set = ModuleSet::new();
    set.add(module(AllocStrategy::Flow));
    let mut w = set.build(cfg(1)).unwrap();

    let mut r = w
        .submit(cmd(MACHINE_ID, 1, 0, "place_machine 1 2 3 1 2 64"))
        .unwrap()
        .revision;
    assert!(w
        .submit(cmd(MACHINE_ID, 2, r, "order 1 2 3 999 1"))
        .is_err());
    r = w
        .submit(cmd(MACHINE_ID, 3, r, "order 1 2 3 1 3"))
        .unwrap()
        .revision;
    assert_eq!(
        snap(&w).1.machines[0].blocked.as_deref(),
        Some("missing_input:1")
    );

    r = w
        .submit(cmd(MACHINE_ID, 4, r, "insert 1 2 3 1 6"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(
            MACHINE_ID,
            5,
            r,
            "place_furnace 4 0 0 40 1 1500 1000 20",
        ))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(MACHINE_ID, 6, r, "furnace_bricks 4 0 0 2"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(MACHINE_ID, 7, r, "furnace_order 4 0 0 1 1500"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(MACHINE_ID, 8, r, "place_rack 7 0 0 4 500"))
        .unwrap()
        .revision;
    let _ = w
        .submit(cmd(MACHINE_ID, 9, r, "rack_put 7 0 0 3"))
        .unwrap()
        .revision;

    // 停电推进：机器、熔炉不交付但保留订单和材料。
    w.advance(500).unwrap();
    assert_eq!(snap(&w).1.machines[0].output_total, 0);

    let r = snap(&w).0;
    let first = w.submit(cmd(MACHINE_ID, 10, r, "power 200")).unwrap();
    let dup = w.submit(cmd(MACHINE_ID, 10, r, "power 200")).unwrap();
    assert_eq!(first, dup);

    // 给电后：机器产出 3 个成品，冷却架完成 3 件，熔炉加热后交付 1 批。
    w.advance(20_000).unwrap();
    let (_, s) = snap(&w);
    assert_eq!(s.machines[0].output_total, 3);
    assert!(s.total_energy > 0);
    assert_eq!(s.furnaces[0].delivered, 1);
    assert_eq!(s.racks[0].cooled, 3);
}

#[test]
fn determinism_and_mid_batch_save_restore_roundtrip() {
    let run = |threads: usize, strategy: AllocStrategy, segmented: bool| {
        let mut set = ModuleSet::new();
        set.add(module(strategy));
        let mut w = set.build(cfg(threads)).unwrap();
        let r = w
            .submit(cmd(MACHINE_ID, 1, 0, "power 200"))
            .unwrap()
            .revision;
        let r = w
            .submit(cmd(MACHINE_ID, 2, r, "place_machine 2 2 2 1 1 64"))
            .unwrap()
            .revision;
        let r = w
            .submit(cmd(MACHINE_ID, 3, r, "insert 2 2 2 1 10"))
            .unwrap()
            .revision;
        let r = w
            .submit(cmd(MACHINE_ID, 4, r, "order 2 2 2 1 4"))
            .unwrap()
            .revision;
        let r = w
            .submit(cmd(MACHINE_ID, 5, r, "place_rack 3 0 0 2 1000"))
            .unwrap()
            .revision;
        w.submit(cmd(MACHINE_ID, 6, r, "rack_put 3 0 0 2")).unwrap();
        if segmented {
            for _ in 0..30 {
                w.advance(50).unwrap();
            }
        } else {
            w.advance(1_500).unwrap();
        }
        (w.digest(), snap(&w).1)
    };
    let (d1, s1) = run(1, AllocStrategy::Flow, false);
    for th in [2, 4, 8] {
        let (dt, st) = run(th, AllocStrategy::Flow, true);
        assert_eq!((dt, st), (d1, s1.clone()));
    }
    let (do1, so1) = run(4, AllocStrategy::Opt, true);
    assert_eq!(so1.machines[0].output_total, s1.machines[0].output_total);
    assert!(so1.machines[0].pos == BlockPos::new(2, 2, 2) && do1 != 0);

    // 系统级存档往返（运行中机器、熔炉与冷却架）及错误版本/损坏字节拒绝。
    let mut sys = mw_mod_machine::MachineSystem::empty(AllocStrategy::Flow);
    sys.command(0, b"power 200").unwrap();
    sys.command(0, b"place_furnace 1 0 0 40 1 1500 1000 20")
        .unwrap();
    sys.command(0, b"furnace_bricks 1 0 0 2").unwrap();
    sys.command(0, b"furnace_order 1 0 0 2 1500").unwrap();
    sys.command(0, b"place_rack 2 0 0 2 1000").unwrap();
    sys.command(0, b"rack_put 2 0 0 2").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[1, 2, 3]).is_err());
}
