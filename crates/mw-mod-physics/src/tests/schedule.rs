//! 固定步长与补算：文档的算例、分段不变、预算顺延、同刻次序。

use super::*;
use crate::advance::{next_step, Step};
use crate::{PhysicsState, MAX_FALL_STEPS, MAX_FLUID_STEPS};

/// 反复推进到 `until`，直到欠时不足一步，返回轮数。每轮后宿主提交拟议写入。
pub(super) fn settle(host: &mut Host, state: &mut PhysicsState, until: u64) -> u32 {
    let mut rounds = 0;
    loop {
        let p = state.advance(host, until);
        host.apply(&p);
        rounds += 1;
        if state.owed_fluid_ms() < 50 && state.owed_fall_ms() < 60 {
            return rounds;
        }
        assert!(rounds < 100, "补算没有收敛");
    }
}

#[test]
fn worked_example_600ms_from_zero() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.advance(&host, 600);
    assert_eq!(state.fluid_steps() * 50, 200);
    assert_eq!(state.fall_steps() * 60, 180);
    assert_eq!((state.owed_fluid_ms(), state.owed_fall_ms()), (400, 420));
    // 没有新增时间也继续分轮追赶，最终共 12 和 10 步。
    let rounds = settle(&mut host, &mut state, 600);
    assert_eq!((state.fluid_steps(), state.fall_steps()), (12, 10));
    assert_eq!((state.owed_fluid_ms(), state.owed_fall_ms()), (0, 0));
    assert!(rounds > 1);
}

#[test]
fn remainder_below_one_step_stays_owed() {
    let host = Host::new();
    let mut state = PhysicsState::new();
    for _ in 0..4 {
        state.advance(&host, 625);
    }
    assert_eq!((state.fluid_steps(), state.fall_steps()), (12, 10));
    assert_eq!((state.owed_fluid_ms(), state.owed_fall_ms()), (25, 25));
}

#[test]
fn time_never_goes_backwards() {
    let host = Host::new();
    let mut state = PhysicsState::new();
    state.advance(&host, 120);
    state.advance(&host, 30);
    assert_eq!(state.now_ms(), 120);
}

#[test]
fn legacy_open_starts_from_now_without_owed_history() {
    let state = PhysicsState::at(3_600_000);
    assert_eq!((state.owed_fluid_ms(), state.owed_fall_ms()), (0, 0));
}

/// 场景：水源、沙柱、悬空花，一并产生流体与下落。
fn scenario(host: &mut Host, state: &mut PhysicsState) {
    let src = host.source();
    host.put([0, 0, 0], src);
    host.put([4, 6, 0], host.sand);
    host.put([4, 5, 0], host.sand);
    host.put([-4, 3, -3], host.flower);
    host.put([6, 0, 6], host.flower);
    for p in [[0, 0, 0], [4, 6, 0], [4, 5, 0], [-4, 3, -3], [6, 0, 6]] {
        state.notify_changed(host, p);
    }
}

#[test]
fn split_calls_reach_the_same_state_as_one_call() {
    let mut a = (Host::new(), PhysicsState::new());
    scenario(&mut a.0, &mut a.1);
    settle(&mut a.0, &mut a.1, 2400);

    let mut b = (Host::new(), PhysicsState::new());
    scenario(&mut b.0, &mut b.1);
    for t in [7, 50, 59, 61, 333, 334, 900, 901, 1500, 2399, 2400] {
        let p = b.1.advance(&b.0, t);
        b.0.apply(&p);
    }
    settle(&mut b.0, &mut b.1, 2400);

    assert_eq!(crate::encode_v1(&a.1), crate::encode_v1(&b.1));
    assert_eq!(a.0.snapshot(10), b.0.snapshot(10));
    // 场景确实动了：沙落地、水铺开、悬空花掉落。
    assert_eq!(a.0.get([4, 0, 0]), a.0.sand);
    assert_eq!(a.0.get([4, 1, 0]), a.0.sand);
    assert_eq!(a.0.get([-4, 3, -3]), air());
    assert_ne!(a.0.get([1, 0, 0]), air());
}

#[test]
fn fluid_budget_carries_over_without_dropping() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    let src = host.source();
    for x in -8..=8 {
        for z in -8..=8 {
            host.put([x, 0, z], src);
            state.notify_changed(&host, [x, 0, z]);
        }
    }
    let queued = state.pending_fluid();
    assert!(queued > 256);
    // 间隔 2 刻：第 2 步才到期，这一步只处理 256 格，其余原样留在队列里。
    state.advance(&host, 100);
    assert_eq!(state.fluid_steps(), 2);
    assert!(state.pending_fluid() >= queued - 256);
    assert!(state.fluid.due.iter().any(|(t, _)| *t <= 2));
}

#[test]
fn falling_budget_carries_over_without_dropping() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    let mut count = 0;
    // 36×36 = 1296 > GRAVITY_BUDGET(1024)：每步最多落 1024 格，剩余 272 格留待后续步。
    for x in -12..24 {
        for z in -12..24 {
            host.put([x, 5, z], host.sand);
            state.notify_changed(&host, [x, 5, z]);
            count += 1;
        }
    }
    assert!(count > crate::GRAVITY_BUDGET);
    let p = state.advance(&host, 60);
    host.apply(&p);
    // 本步 1024 颗各落一格（共 2048 条写入），新位置延后并回队列；其余 272 颗原样留队。
    assert_eq!(p.sets.len(), 2 * crate::GRAVITY_BUDGET);
    assert_eq!(state.pending_gravity(), count);
    settle(&mut host, &mut state, 6_000);
    let mut landed = 0;
    for x in -12..24 {
        for z in -12..24 {
            landed += (host.get([x, 0, z]) == host.sand) as usize;
        }
    }
    assert_eq!(landed, count);
    assert_eq!(state.pending_gravity(), 0);
}

#[test]
fn same_instant_runs_fluid_before_fall() {
    // 300 ms 同刻：流体第 6 步与下落第 5 步。
    assert_eq!(next_step(5, 4, 300), Some(Step::Fluid));
    assert_eq!(next_step(6, 4, 300), Some(Step::Fall));
    assert_eq!(next_step(6, 5, 300), None);
}

#[test]
fn first_round_runs_in_due_order_and_stops_at_capped_class() {
    let (mut f, mut g, mut order) = (0u64, 0u64, Vec::new());
    while let Some(k) = next_step(f, g, 600) {
        let (done, cap) = match k {
            Step::Fluid => (f, MAX_FLUID_STEPS),
            Step::Fall => (g, MAX_FALL_STEPS),
        };
        if done >= u64::from(cap) {
            break;
        }
        order.push(k);
        if k == Step::Fluid {
            f += 1
        } else {
            g += 1
        }
    }
    use Step::{Fall as G, Fluid as F};
    // 50 60 100 120 150 180 200，下一个是 240 的下落步，已满三步，本轮停。
    assert_eq!(order, [F, G, F, G, F, G, F]);
}

#[test]
fn skip_to_drops_frozen_time_but_keeps_the_queues() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    host.put(STONE_TOP_SAND, host.sand);
    state.notify_changed(&host, STONE_TOP_SAND);
    state.advance(&host, 100);
    let pending = state.pending_gravity();
    assert!(pending > 0);
    state.skip_to(60_000);
    assert_eq!((state.owed_fluid_ms(), state.owed_fall_ms()), (0, 0));
    assert_eq!(state.now_ms(), 60_000);
    assert_eq!(state.pending_gravity(), pending, "队列原样保留");
    state.skip_to(10);
    assert_eq!(state.now_ms(), 60_000, "不倒退");
}

#[test]
fn dropping_the_backlog_resumes_at_normal_speed_and_keeps_the_queues() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    state.advance(&host, 60_000);
    host.put(STONE_TOP_SAND, host.sand);
    state.notify_changed(&host, STONE_TOP_SAND);
    let pending = state.pending_gravity();
    assert!(pending > 0 && state.owed_fluid_ms() > 1000);
    state.drop_backlog();
    assert_eq!((state.owed_fluid_ms(), state.owed_fall_ms()), (0, 0));
    assert_eq!(state.now_ms(), 60_000, "时钟不动");
    assert_eq!(state.pending_gravity(), pending, "队列原样保留");
    let steps = state.fluid_steps();
    state.advance(&host, 60_050);
    assert_eq!(state.fluid_steps(), steps + 1, "之后每 50 毫秒只走一步");
}

const STONE_TOP_SAND: [i32; 3] = [0, 5, 0];

#[test]
fn adopting_chunks_one_by_one_equals_rebuilding_them_together() {
    let mut host = Host::new();
    host.put([0, 3, 0], host.sand);
    host.put([20, 3, 4], host.flower);
    let chunks = [[0, 0, 0], [1, 0, 0], [0, 0, 1], [-1, -1, 0]];
    let whole = PhysicsState::rebuild_from_loaded(500, &host, &chunks);
    let mut each = PhysicsState::at(500);
    for c in chunks.iter().rev() {
        each.adopt_chunks(&host, &[*c]);
    }
    assert_eq!(whole, each);
    assert_eq!(whole.pending_gravity(), 1);
    assert_eq!(whole.pending_support(), 1);
}

/// 提供区块方块种类的视图：包住 [`Host`]，种类取自区块调色板。
struct WithKinds<'a>(&'a Host);

impl PhysicsRead for WithKinds<'_> {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.0.block(pos)
    }

    fn registry(&self) -> &dyn BlockRegistry {
        self.0.registry()
    }

    fn chunk_blocks(&self, chunk: Pos) -> Option<Vec<BlockId>> {
        let at = mw_world::ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        self.0.world.chunk(at).map(|c| c.palette().to_vec())
    }
}

#[test]
fn skipping_chunks_by_kind_gives_the_same_queues_as_scanning_every_cell() {
    let mut host = Host::new();
    host.put([0, 3, 0], host.sand);
    host.put([20, 3, 4], host.flower);
    let source = host.source();
    host.put([40, 1, 1], source);
    let chunks = [[0, 0, 0], [1, 0, 0], [2, 0, 0], [0, 0, 1], [-1, -1, 0]];
    let scanned = PhysicsState::rebuild_from_loaded(500, &host, &chunks);
    let by_kind = PhysicsState::rebuild_from_loaded(500, &WithKinds(&host), &chunks);
    assert_eq!(scanned, by_kind);
    let mut fluid_scan = PhysicsState::at(500);
    let mut fluid_kind = PhysicsState::at(500);
    for c in chunks {
        fluid_scan.notify_chunk(&host, c);
        fluid_kind.notify_chunk(&WithKinds(&host), c);
    }
    assert_eq!(fluid_scan, fluid_kind);
}
