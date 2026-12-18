//! 电网试点完整验收：1/2/4/8 线程 10,000 步一致性（验收 2）、Flow/Opt 对照（验收 10）与多线程耗时（验收 11）。

use mw_mod_power::{PowerModule, PowerSnapshot, Strategy, POWER_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, System, Wake, WorldConfig,
};
use std::time::Instant;

struct TickCounter(&'static str, u64);
impl System for TickCounter {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.0
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.1 = self.1.wrapping_add(ctx.now_ms() ^ ctx.seed());
        Wake::EveryTick
    }
    fn snapshot(&self) -> u64 {
        self.1
    }
    fn save(&self) -> Vec<u8> {
        self.1.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        Ok(Self(
            self.0,
            u64::from_le_bytes(b.try_into().map_err(|_| "bad")?),
        ))
    }
}

struct TenCounters;
impl Module for TenCounters {
    fn id(&self) -> &'static str {
        "base:pilot_counters"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        for i in 0..10 {
            let name: &'static str = Box::leak(format!("base:pc_{i:02}").into_boxed_str());
            b.system(TickCounter(name, 0))?;
        }
        Ok(())
    }
}

fn build_cmds() -> Vec<(u64, String)> {
    let mut out = Vec::with_capacity(1000);
    let mut rng = 0x1234_5678_9abc_def0_u64;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    for idx in 0..1000 {
        let step = (idx as u64) * 10;
        let line = if idx % 3 == 0 {
            let gen = (next() % 20) as usize;
            let p = 5 + (next() % 26);
            format!("supply {gen} {p}")
        } else {
            let load = (next() % 200) as usize;
            let p = 1 + (next() % 25);
            format!("demand {load} {p}")
        };
        out.push((step, line));
    }
    out
}

fn run_pilot(threads: usize, strategy: Strategy) -> (Vec<u64>, PowerSnapshot, u128) {
    let cmds = build_cmds();
    let mut set = ModuleSet::new();
    set.add(PowerModule::new(strategy)).add(TenCounters);
    let mut world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads,
            seed: 77,
        })
        .unwrap();

    let mut digests = Vec::with_capacity(100);
    let mut cmd_idx = 0usize;
    let mut rev = 0u64;
    let t0 = Instant::now();
    for step in 0..10_000_u64 {
        while cmd_idx < cmds.len() && cmds[cmd_idx].0 == step {
            let receipt = world
                .submit(RawCmd {
                    player: 1,
                    op: cmd_idx as u64,
                    expected_revision: rev,
                    target: POWER_ID.into(),
                    payload: cmds[cmd_idx].1.as_bytes().to_vec(),
                })
                .unwrap();
            rev = receipt.revision;
            cmd_idx += 1;
        }
        world.step().unwrap();
        rev = world.revision(POWER_ID).unwrap();
        if (step + 1) % 100 == 0 {
            digests.push(world.digest());
        }
    }
    let elapsed_ns = t0.elapsed().as_nanos();
    let snap = *world.snapshot_of::<PowerSnapshot>(POWER_ID).unwrap().1;
    (digests, snap, elapsed_ns)
}

#[test]
fn pilot_10000_steps_thread_independent() {
    let (d1, s1, ns1) = run_pilot(1, Strategy::Flow);
    let (d2, _, _) = run_pilot(2, Strategy::Flow);
    let (d4, _, ns4) = run_pilot(4, Strategy::Flow);
    let (d8, _, _) = run_pilot(8, Strategy::Flow);

    assert_eq!(d1.len(), 100);
    assert_eq!(d1, d2);
    assert_eq!(d1, d4);
    assert_eq!(d1, d8);
    assert!(s1.delivered > 0);
    eprintln!(
        "pilot 10k steps: t1_ms={:.2}, t4_ms={:.2}",
        ns1 as f64 / 1e6,
        ns4 as f64 / 1e6
    );
}

#[test]
fn flow_and_opt_stability_and_opt_not_worse() {
    let (flow_a, snap_flow, _) = run_pilot(1, Strategy::Flow);
    let (flow_b, _, _) = run_pilot(4, Strategy::Flow);
    assert_eq!(flow_a, flow_b);

    let (opt_a, snap_opt, _) = run_pilot(1, Strategy::Opt);
    let (opt_b, _, _) = run_pilot(4, Strategy::Opt);
    assert_eq!(opt_a, opt_b);

    assert!(
        snap_opt.delivered >= snap_flow.delivered,
        "opt={} < flow={}",
        snap_opt.delivered,
        snap_flow.delivered
    );
}
