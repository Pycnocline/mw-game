//! 热能与可再生发电接线模块（mw-mod-thermal）契约测试。

use mw_mod_thermal::{ThermalGenerated, ThermalModule, ThermalSnapshot, ThermalSystem, THERMAL_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 41,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, expected_revision: u64, text: &str) -> RawCmd {
    RawCmd {
        target: THERMAL_ID.into(),
        player: 1,
        op,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct GenObs(Arc<Mutex<Vec<ThermalGenerated>>>);

impl System for GenObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:thermal_obs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut g = self.0.lock().unwrap();
        let mut any = false;
        for (_, ev) in ctx.events::<ThermalGenerated>() {
            g.push(*ev);
            any = true;
        }
        drop(g);
        if any {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}

struct ObsMod(GenObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:thermal_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn snap(w: &World) -> &ThermalSnapshot {
    w.snapshot::<ThermalSnapshot>().unwrap().1
}

#[test]
fn boiler_turbine_renewables_and_idle() {
    let mut idle_set = ModuleSet::new();
    idle_set.add(ThermalModule);
    let mut idle_w = idle_set.build(cfg(1)).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 0);

    let obs = GenObs::default();
    let mut set = ModuleSet::new();
    set.add(ThermalModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    let r1 = w
        .submit(cmd(1, 0, "boiler_add 1 3 4000 180 180"))
        .unwrap()
        .revision;
    let r2 = w.submit(cmd(2, r1, "fuel_add 1 coal 10")).unwrap();
    let fuel_after = u64::from_le_bytes(r2.output.try_into().unwrap());
    assert_eq!(fuel_after, 10_000_000);
    let r3 = w
        .submit(cmd(3, r2.revision, "turbine_add 1 iron 1 200 120 200"))
        .unwrap()
        .revision;
    let r4 = w.submit(cmd(4, r3, "solar_add 2 20")).unwrap().revision;
    let _ = w.submit(cmd(5, r4, "wind_add 3 16 10 0")).unwrap();

    // 推进 120 秒跨越白天与高温产汽期，验证锅炉、汽轮机和风光共同发电。
    w.advance(120_000).unwrap();
    assert_eq!(w.dropped_events(), 0);
    let s = snap(&w);
    assert_eq!(s.boiler_count, 1);
    assert_eq!(s.turbine_count, 1);
    assert_eq!(s.renewable_count, 2);
    assert!(s.total_steam_ml > 0);
    assert!(s.total_fuel_mheat < fuel_after);
    assert!(s.total_energy_mu > 0);
    assert!(s.boilers[0].heat_permille > 0);
    assert!(s.turbines[0].run_ms > 500);
    let prev_run_ms = s.turbines[0].run_ms;

    let evs = obs.0.lock().unwrap();
    assert!(evs.iter().any(|e| e.kind == 0 && e.energy_mu > 0));
    assert!(evs.iter().any(|e| e.kind == 1 && e.energy_mu > 0));
    assert!(evs.iter().any(|e| e.kind == 2 && e.energy_mu > 0));
    drop(evs);

    let rev = w.snapshot::<ThermalSnapshot>().unwrap().0;
    let r_swap = w
        .submit(cmd(6, rev, "rotor_swap 1 steel"))
        .unwrap()
        .revision;
    let _ = w.submit(cmd(7, r_swap, "fuel_add 1 coal 10")).unwrap();
    w.advance(500).unwrap();
    let new_run_ms = snap(&w).turbines[0].run_ms;
    assert!(new_run_ms > 0 && new_run_ms <= 500 && new_run_ms < prev_run_ms);
}

fn drive(threads: usize, segmented: bool) -> (u64, ThermalSnapshot) {
    let mut set = ModuleSet::new();
    set.add(ThermalModule);
    let mut w = set.build(cfg(threads)).unwrap();
    let r1 = w
        .submit(cmd(1, 0, "boiler_add 1 2 2000 120 120"))
        .unwrap()
        .revision;
    let r2 = w
        .submit(cmd(2, r1, "fuel_add 1 charcoal 8"))
        .unwrap()
        .revision;
    let r3 = w
        .submit(cmd(3, r2, "turbine_add 1 iron 1 200 100 200"))
        .unwrap()
        .revision;
    let r4 = w.submit(cmd(4, r3, "solar_add 2 12")).unwrap().revision;
    let _ = w.submit(cmd(5, r4, "wind_add 3 10 8 10")).unwrap();
    if segmented {
        for _ in 0..40 {
            w.step().unwrap();
        }
    } else {
        w.advance(2_000).unwrap();
    }
    (w.digest(), snap(&w).clone())
}

#[test]
fn determinism_idempotency_and_validation() {
    let (d1, s1) = drive(1, false);
    for th in [2, 4, 8] {
        assert_eq!(drive(th, true), (d1, s1.clone()));
        assert_eq!(drive(th, false), (d1, s1.clone()));
    }

    let mut set = ModuleSet::new();
    set.add(ThermalModule);
    let mut w = set.build(cfg(1)).unwrap();
    let r1 = w.submit(cmd(1, 0, "boiler_add 1 1 500 20 20")).unwrap();
    let replay = w.submit(cmd(1, 0, "boiler_add 1 1 500 20 20")).unwrap();
    assert_eq!(r1, replay);
    assert!(w.submit(cmd(1, 0, "boiler_add 1 2 500 20 20")).is_err());

    let rev = r1.revision;
    assert!(w.submit(cmd(2, rev, "")).is_err());
    assert!(w.submit(cmd(3, rev, "unknown 1")).is_err());
    assert!(w.submit(cmd(4, rev, "boiler_add 2 10 500 20 20")).is_err());
    assert!(w.submit(cmd(5, rev, "fuel_add 1 unknown_fuel 1")).is_err());
    assert!(w
        .submit(cmd(6, rev, "turbine_add 1 mythril 1 200 100 200"))
        .is_err());
    assert!(w.submit(cmd(7, rev, "wind_add 2 10 0 101")).is_err());
}

#[test]
fn save_restore_and_disable_module() {
    let mut set = ModuleSet::new();
    set.add(ThermalModule);
    let mut w = set.build(cfg(1)).unwrap();
    let r1 = w
        .submit(cmd(1, 0, "boiler_add 1 1 500 20 20"))
        .unwrap()
        .revision;
    let r2 = w.submit(cmd(2, r1, "fuel_add 1 coal 5")).unwrap().revision;
    let r3 = w
        .submit(cmd(3, r2, "turbine_add 1 iron 1 200 50 200"))
        .unwrap()
        .revision;
    let _ = w.submit(cmd(4, r3, "wind_add 2 15 12 0")).unwrap();
    w.advance(5_000).unwrap();

    let mut sys = ThermalSystem::empty();
    sys.command(0, b"boiler_add 1 1 500 20 20").unwrap();
    sys.command(0, b"fuel_add 1 coal 5").unwrap();
    sys.command(0, b"turbine_add 1 iron 1 200 50 200").unwrap();
    sys.command(0, b"solar_add 2 10").unwrap();
    sys.command(0, b"wind_add 3 15 12 0").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[0xAA, 0xBB]).is_err());
    assert!(snap(&w).total_steam_ml > 0);

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(ThermalModule)
        .add(ObsMod(GenObs::default()))
        .disable(THERMAL_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<ThermalSnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
