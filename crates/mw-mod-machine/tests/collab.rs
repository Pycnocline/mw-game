//! 加工机器与电网快照、结构事件协作及停用保留契约测试。

use mw_mod_machine::{AllocStrategy, MachineModule, MachineSnapshot, RecipeSpec, MACHINE_ID};
use mw_power::PowerSnapshot;
use mw_runtime::{Context, Module, ModuleSet, RawCmd, Stage, System, Wake, WorldConfig};
use mw_structure::StructureChanged;

fn cmd(target: &str, op: u64, rev: u64, payload: &str) -> RawCmd {
    RawCmd {
        target: target.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.as_bytes().to_vec(),
    }
}

fn stamp_module() -> MachineModule {
    MachineModule::new(
        AllocStrategy::Opt,
        vec![RecipeSpec {
            id: 1,
            name: "base:stamp_copper_plate".into(),
            min_tier: 1,
            inputs: vec![(1, 2)],
            outputs: vec![(2, 1)],
            duration_ms: 1_000,
            power: 20,
        }],
    )
}

#[derive(Default)]
struct StubPower {
    granted: u64,
}
impl System for StubPower {
    type Snapshot = PowerSnapshot;
    fn name(&self) -> &'static str {
        "base:power"
    }
    fn stage(&self) -> Stage {
        Stage::PreSim
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.granted = std::str::from_utf8(payload)
            .unwrap()
            .parse()
            .map_err(|_| "bad".to_string())?;
        Ok(vec![])
    }
    fn snapshot(&self) -> PowerSnapshot {
        PowerSnapshot {
            available: self.granted,
            requested: 0,
            granted: self.granted,
            delivered: 0,
        }
    }
    fn save(&self) -> Vec<u8> {
        self.granted.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self {
            granted: u64::from_le_bytes(bytes.try_into().map_err(|_| "len".to_string())?),
        })
    }
}

#[derive(Default)]
struct StubStructure {
    sent: bool,
}
impl System for StubStructure {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        "base:structure"
    }
    fn stage(&self) -> Stage {
        Stage::PreSim
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if !self.sent {
            self.sent = true;
            ctx.emit(StructureChanged {
                formed: 2,
                tracked: 3,
            });
            ctx.changed();
        }
        Wake::Idle
    }
    fn snapshot(&self) {}
    fn save(&self) -> Vec<u8> {
        vec![u8::from(self.sent)]
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        Ok(Self {
            sent: b.first().copied().unwrap_or(0) != 0,
        })
    }
}

struct CollabModules;
impl Module for CollabModules {
    fn id(&self) -> &'static str {
        "base:collab"
    }
    fn build(&self, b: &mut mw_runtime::Builder) -> Result<(), mw_runtime::BuildError> {
        b.system(StubPower::default())?;
        b.system(StubStructure::default())
    }
}

#[test]
fn subscribes_to_power_snapshot_structure_events_and_disable() {
    let cfg = WorldConfig {
        seed: 42,
        tick_ms: 50,
        threads: 2,
    };
    let mut set = ModuleSet::new();
    set.add(CollabModules).add(stamp_module());
    let mut w = set.build(cfg).unwrap();

    w.submit(cmd("base:power", 1, 0, "100")).unwrap();
    let r = w.snapshot::<MachineSnapshot>().unwrap().0;
    let r = w
        .submit(cmd(MACHINE_ID, 2, r, "place_machine 0 0 0 1 1 64"))
        .unwrap()
        .revision;
    let r = w
        .submit(cmd(MACHINE_ID, 3, r, "insert 0 0 0 1 4"))
        .unwrap()
        .revision;
    w.submit(cmd(MACHINE_ID, 4, r, "order 0 0 0 1 2")).unwrap();
    w.advance(3_000).unwrap();
    assert_eq!(w.dropped_events(), 0);
    let (_, s) = w.snapshot::<MachineSnapshot>().unwrap();
    assert_eq!(
        (s.power_granted, s.structures_formed, s.structures_tracked),
        (100, 2, 3)
    );
    assert_eq!(s.machines[0].output_total, 2);

    // 停用本模块时同级模块正常工作。
    let mut trimmed = ModuleSet::new();
    trimmed
        .add(CollabModules)
        .add(stamp_module())
        .disable(MACHINE_ID);
    let mut dw = trimmed.build(WorldConfig::default()).unwrap();
    dw.submit(cmd("base:power", 1, 0, "80")).unwrap();
    dw.advance(500).unwrap();
    assert_eq!(dw.snapshot::<PowerSnapshot>().unwrap().1.granted, 80);
    assert!(dw.snapshot::<MachineSnapshot>().is_none());
}

#[test]
fn disabled_external_grid_cannot_grant_saved_power() {
    let mut set = ModuleSet::new();
    set.add(CollabModules).add(stamp_module());
    let mut w = set.build(WorldConfig::default()).unwrap();
    w.submit(cmd("base:power", 1, 0, "100")).unwrap();
    for (i, s) in [
        "place_machine 0 0 0 1 1 64",
        "insert 0 0 0 1 2",
        "order 0 0 0 1 1",
    ]
    .iter()
    .enumerate()
    {
        w.submit(cmd(
            MACHINE_ID,
            2 + i as u64,
            w.revision(MACHINE_ID).unwrap(),
            s,
        ))
        .unwrap();
    }
    w.advance(500).unwrap();
    let mut store = mw_runtime::MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut trimmed = ModuleSet::new();
    trimmed
        .add(CollabModules)
        .add(stamp_module())
        .disable("base:collab");
    let mut resumed = trimmed.build(WorldConfig::default()).unwrap();
    resumed.load(&mut store).unwrap();
    resumed.advance(2_000).unwrap();
    let (rev, stalled) = resumed.snapshot::<MachineSnapshot>().unwrap();
    assert_eq!(stalled.power_granted, 0);
    assert_eq!(stalled.machines[0].running_batches, 1);
    assert_eq!(
        stalled.machines[0].energy_used,
        w.snapshot::<MachineSnapshot>().unwrap().1.machines[0].energy_used
    );
    resumed.submit(cmd(MACHINE_ID, 5, rev, "power 20")).unwrap();
    resumed.advance(500).unwrap();
    assert_eq!(
        resumed.snapshot::<MachineSnapshot>().unwrap().1.machines[0].output_total,
        1
    );
}
