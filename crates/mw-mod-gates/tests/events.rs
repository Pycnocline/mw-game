//! 门信号口与解封奖杯事件：每个相位变化和每次达成只发一次。
use mw_gates::world_gate_network_later::GateSignal;
use mw_mod_gates::{GateEvent, GatesModule, GATES_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};

#[derive(Default)]
struct Tap(Vec<GateEvent>);
impl System for Tap {
    type Snapshot = Vec<GateEvent>;
    fn name(&self) -> &'static str {
        "base:gate_tap"
    }
    fn stage(&self) -> Stage {
        Stage::PostSim
    }
    fn first_wake(&self) -> Wake {
        Wake::At(1)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.0.extend(ctx.events::<GateEvent>().map(|(_, e)| *e));
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> Self::Snapshot {
        self.0.clone()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}
struct TapModule;
impl Module for TapModule {
    fn id(&self) -> &'static str {
        "base:gate_tap"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Tap::default())
    }
}

fn run(w: &mut World, text: &str) {
    let rev = w.revision(GATES_ID).unwrap();
    w.submit(RawCmd {
        target: GATES_ID.into(),
        player: 1,
        op: rev + 1,
        expected_revision: rev,
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

fn events(w: &World) -> Vec<GateEvent> {
    w.snapshot::<Vec<GateEvent>>().unwrap().1.clone()
}

#[test]
fn gate_signals_and_unseal_trophies_fire_once() {
    let mut set = ModuleSet::new();
    set.add(GatesModule).add(TapModule);
    let mut w = set
        .build(WorldConfig {
            seed: 17,
            ..Default::default()
        })
        .unwrap();
    run(&mut w, "gate 0 near");
    run(&mut w, "supply 9000 40 50");
    run(&mut w, "dial 0 3");
    w.advance(5000).unwrap();
    run(&mut w, "close");
    w.advance(100).unwrap();
    let ev = events(&w);
    let count = |e: GateEvent| ev.iter().filter(|x| **x == e).count();
    assert_eq!(count(GateEvent::Signal(GateSignal::Open)), 1);
    assert_eq!(count(GateEvent::Signal(GateSignal::Closed)), 1);
    assert_eq!(count(GateEvent::Signal(GateSignal::Incoming)), 0);
    for z in 1..=6 {
        run(&mut w, &format!("trial {z} 400"));
        w.advance(100).unwrap();
    }
    let ev = events(&w);
    assert_eq!(
        ev.iter().filter(|e| **e == GateEvent::FirstUnseal).count(),
        1
    );
    let all: Vec<_> = ev
        .iter()
        .filter(|e| matches!(e, GateEvent::AllUnsealed(_)))
        .collect();
    assert_eq!(all.len(), 1);
}
