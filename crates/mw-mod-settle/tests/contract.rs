//! 离线追帧结算接线模块（mw-mod-settle）追帧与稳态等效性契约测试。

use mw_mod_settle::{catch_up_world, NoSteady, RuntimeSteady, SteadyOracle, SteadyRun};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, System, Wake, World, WorldConfig,
};
use mw_settle::Policy;

const PERIOD_MS: u64 = 100;

struct StubProd {
    stock: u64,
    progress_ms: u64,
    delivered: u64,
}
impl Default for StubProd {
    fn default() -> Self {
        Self {
            stock: 50,
            progress_ms: 0,
            delivered: 0,
        }
    }
}
impl System for StubProd {
    type Snapshot = (u64, u64, u64);
    fn name(&self) -> &'static str {
        "base:prod"
    }
    fn first_wake(&self) -> Wake {
        Wake::At(PERIOD_MS)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        if self.stock > 0 {
            self.stock -= 1;
            self.delivered += 1;
            ctx.changed();
        }
        if self.stock > 0 {
            Wake::At(ctx.now_ms() + PERIOD_MS)
        } else {
            Wake::Idle
        }
    }
    fn steady_span(&self, _: &mw_runtime::SteadyContext<'_>) -> Option<mw_runtime::SteadySpan> {
        Some(mw_runtime::SteadySpan {
            period_ms: PERIOD_MS,
            max_cycles: self.stock.saturating_sub(1),
        })
    }
    fn steady_after(&self, _: &mw_runtime::SteadyContext<'_>, ms: u64) -> Option<Self> {
        let n = ms / PERIOD_MS;
        Some(Self {
            stock: self.stock.checked_sub(n)?,
            progress_ms: self.progress_ms,
            delivered: self.delivered.checked_add(n)?,
        })
    }
    fn snapshot(&self) -> Self::Snapshot {
        (self.stock, self.progress_ms, self.delivered)
    }
    fn save(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(24);
        out.extend_from_slice(&self.stock.to_le_bytes());
        out.extend_from_slice(&self.progress_ms.to_le_bytes());
        out.extend_from_slice(&self.delivered.to_le_bytes());
        out
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        if b.len() != 24 {
            return Err("bad".into());
        }
        let read_u64 = |s: &[u8]| -> Result<u64, String> {
            Ok(u64::from_le_bytes(
                s.try_into().map_err(|_| "bad".to_string())?,
            ))
        };
        Ok(Self {
            stock: read_u64(&b[0..8])?,
            progress_ms: read_u64(&b[8..16])?,
            delivered: read_u64(&b[16..24])?,
        })
    }
}

struct ProdModule;
impl Module for ProdModule {
    fn id(&self) -> &'static str {
        "base:prod"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(StubProd::default())
    }
}

fn prod_world(threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(ProdModule);
    set.build(WorldConfig {
        seed: 7,
        tick_ms: PERIOD_MS as u32,
        threads,
    })
    .unwrap()
}

#[test]
fn budgeted_catchup_matches_single_world_advance() {
    let mut ref_world = prod_world(1);
    ref_world.advance(2_350).unwrap();

    let mut cut_world = prod_world(1);
    let policy = Policy {
        max_settle_ms: 100_000,
    };
    let mut rounds = 0;
    loop {
        rounds += 1;
        let out = catch_up_world(&mut cut_world, policy, 0, 2_350, 3, NoSteady).unwrap();
        assert!(!out.dormant);
        if out.progress.done {
            break;
        }
    }
    assert!(rounds > 1);
    assert_eq!(cut_world.now_ms(), ref_world.now_ms());
    assert_eq!(cut_world.digest(), ref_world.digest());
    assert_eq!(
        cut_world.snapshot::<(u64, u64, u64)>().unwrap().1,
        ref_world.snapshot::<(u64, u64, u64)>().unwrap().1
    );
}

struct RejectJump;
impl SteadyOracle for RejectJump {
    fn steady_run(&self, world: &World, now_ms: u64) -> Option<SteadyRun> {
        let &(stock, _, _) = world.snapshot::<(u64, u64, u64)>()?.1;
        let next = world.next_wake_ms()?;
        if stock > 2 && next == now_ms + PERIOD_MS {
            Some(SteadyRun {
                period_ms: PERIOD_MS,
                max_cycles: stock - 1,
            })
        } else {
            None
        }
    }
}

#[test]
fn steady_jump_and_unproven_fallback_match_event_by_event_and_cap_dormant() {
    let mut exact = prod_world(1);
    exact.advance(3_000).unwrap();

    let policy = Policy {
        max_settle_ms: 100_000,
    };
    let mut fast = prod_world(1);
    let out_fast = catch_up_world(&mut fast, policy, 0, 3_000, 10, RuntimeSteady).unwrap();
    assert!(out_fast.progress.done && out_fast.steady_jumps >= 1);
    assert_eq!(
        (fast.now_ms(), fast.digest()),
        (exact.now_ms(), exact.digest())
    );

    let mut fallback = prod_world(1);
    let cut = catch_up_world(&mut fallback, policy, 0, 3_000, 1, RejectJump).unwrap();
    assert!(!cut.progress.done);
    assert_eq!((cut.progress.reached_ms, cut.fallback_steps), (100, 1));
    let out_fb = catch_up_world(&mut fallback, policy, 0, 3_000, 29, RejectJump).unwrap();
    assert!(out_fb.progress.done && out_fb.fallback_steps >= 1);
    assert_eq!(
        (fallback.now_ms(), fallback.digest()),
        (exact.now_ms(), exact.digest())
    );

    let mut capped = prod_world(1);
    let short_policy = Policy { max_settle_ms: 500 };
    let out_cap = catch_up_world(&mut capped, short_policy, 1_000, 5_000, 50, NoSteady).unwrap();
    assert!(out_cap.dormant && out_cap.progress.done && capped.now_ms() == 1_500);
}

#[test]
fn joint_commits_are_never_bypassed_by_individual_proofs() {
    use mw_mod_settle::{SettleModule, SettleSystem, SETTLE_ID};
    let mut modules = ModuleSet::new();
    modules.add(ProdModule).add(SettleModule::default());
    modules.coordinate::<StubProd, SettleSystem>("base:prod", SETTLE_ID, |line, _, _| {
        line.stock -= 1;
        (true, false)
    });
    let mut w = modules
        .build(WorldConfig {
            tick_ms: PERIOD_MS as u32,
            ..WorldConfig::default()
        })
        .unwrap();
    assert_eq!(w.steady_span(), None);
    let out = catch_up_world(&mut w, Policy::default(), 0, 1000, 10, RuntimeSteady).unwrap();
    assert_eq!((out.steady_jumps, out.progress.steps), (0, 10));
    assert_eq!(w.snapshot::<(u64, u64, u64)>().unwrap().1, &(30, 0, 10));
}
