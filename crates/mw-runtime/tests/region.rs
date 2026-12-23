//! 区域分片：线程数无关、与串行站点逐字节一致，以及两阶段边界交换的确定性。

use mw_coord::Coord;
use mw_runtime::sites::{Site, Sites};
use mw_runtime::{
    step_shards, BuildError, Builder, Module, ModuleSet, Par, RawCmd, RegionGrid, RegionId, Shard,
    ThreadBudget, ThreadMode, WorldConfig,
};
use std::collections::BTreeMap;
use std::num::NonZeroU64;

#[derive(Clone)]
struct Mill {
    acc: u64,
    period: u64,
}

impl Site for Mill {
    const ID: &'static str = "base:mill";
    type View = u64;
    fn place(args: &[&str]) -> Result<Self, String> {
        Ok(Self {
            acc: 1,
            period: args[0].parse().map_err(|_| "period")?,
        })
    }
    fn edit(&mut self, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(self.period)
    }
    fn advance(&mut self, from: u64, to: u64, seed: u64) -> bool {
        let mut h = self.acc ^ seed ^ to ^ from.rotate_left(7);
        for _ in 0..50 {
            h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(13) ^ 0xA5;
        }
        self.acc = h;
        h % 3 != 0
    }
    fn view(&self) -> u64 {
        self.acc
    }
    fn encode(&self) -> Vec<u8> {
        [self.acc.to_le_bytes(), self.period.to_le_bytes()].concat()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        Ok(Self {
            acc: u64::from_le_bytes(b[..8].try_into().map_err(|_| "len")?),
            period: u64::from_le_bytes(b[8..16].try_into().map_err(|_| "len")?),
        })
    }
}

struct Mod(Option<(RegionGrid, usize)>);
impl Module for Mod {
    fn id(&self) -> &'static str {
        "base:mills"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let mut s = Sites::<Mill>::new(b.seed());
        if let Some((g, n)) = self.0 {
            s = s.sharded(g, n);
        }
        b.system(s)
    }
}

fn run(shard: Option<(RegionGrid, usize)>, threads: usize) -> Vec<u64> {
    let mut set = ModuleSet::new();
    set.add(Mod(shard));
    let mut w = set
        .build(WorldConfig {
            tick_ms: 50,
            threads,
            seed: 7,
        })
        .unwrap();
    // 跨多个区域的 600 台，周期各异，含负坐标。
    for (op, i) in (1u64..).zip(0..600i32) {
        let (x, z) = ((i * 37) % 401 - 200, (i / 7 * 53 + i % 7 * 3) % 401 - 200);
        let rev = w.revision("base:mill").unwrap();
        w.submit(RawCmd {
            player: 1,
            op,
            expected_revision: rev,
            target: "base:mill".into(),
            payload: format!("place {x} {} {z} {}", i % 5, 50 * (1 + i as u64 % 4)).into_bytes(),
        })
        .unwrap();
    }
    let mut out = Vec::new();
    for _ in 0..40 {
        w.advance(250).unwrap();
        out.push(w.digest());
    }
    out.push(w.dropped_events());
    out
}

#[test]
fn sharded_sites_match_serial_for_every_thread_count() {
    let base = run(None, 1);
    for threads in [1, 2, 4, 8] {
        assert_eq!(run(Some((RegionGrid::default(), 1)), threads), base);
        assert_eq!(run(Some((RegionGrid::new(0), 1)), threads), base);
    }
}

#[test]
fn region_of_block_floors_negative_coordinates() {
    let g = RegionGrid::new(2);
    let r = |x, z| g.of_block(mw_runtime::BlockPos::new(x, 5, z));
    assert_eq!(r(0, 0), RegionId { x: 0, z: 0 });
    assert_eq!(r(63, 63), RegionId { x: 0, z: 0 });
    assert_eq!(r(64, -1), RegionId { x: 1, z: -1 });
    assert_eq!(r(-64, -65), RegionId { x: -1, z: -2 });
}

/// 一维热扩散：每区存一段单元格，边缘单元向邻区送出一半差值。
struct Strip {
    id: Coord,
    cells: Vec<i64>,
}
impl Shard for Strip {
    type Msg = (Coord, i64);
    fn compute(&mut self, _: u64, out: &mut Vec<(RegionId, Self::Msg)>) {
        let n = self.cells.len();
        let flow: Vec<i64> = (0..n - 1)
            .map(|i| self.cells[i] / 8 - self.cells[i + 1] / 8)
            .collect();
        for (i, f) in flow.into_iter().enumerate() {
            self.cells[i] -= f;
            self.cells[i + 1] += f;
        }
        let l = self.cells[0] / 4;
        let r = *self.cells.last().unwrap() / 4;
        self.cells[0] -= l;
        *self.cells.last_mut().unwrap() -= r;
        out.push((
            RegionId {
                x: self.id - 1,
                z: 0,
            },
            (self.id, l),
        ));
        out.push((
            RegionId {
                x: self.id + 1,
                z: 0,
            },
            (self.id, r),
        ));
    }
    fn apply(&mut self, _: u64, inbox: Vec<Self::Msg>) {
        for (from, v) in inbox {
            let i = if from < self.id {
                0
            } else {
                self.cells.len() - 1
            };
            self.cells[i] += v;
        }
    }
}

fn diffuse(threads: usize) -> (Vec<Vec<i64>>, usize) {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap();
    let par = if threads > 1 {
        Par::with_pool(&pool)
    } else {
        Par::serial()
    };
    let mut shards: BTreeMap<RegionId, Strip> = (0..16)
        .map(|i| {
            let mut cells = vec![0; 8];
            cells[3] = 1000 * (i as i64 + 1);
            (RegionId { x: i, z: 0 }, Strip { id: i, cells })
        })
        .collect();
    let mut dropped = 0;
    for t in 0..50 {
        dropped += step_shards(&mut shards, t, par);
    }
    (shards.into_values().map(|s| s.cells).collect(), dropped)
}

#[test]
fn two_phase_exchange_is_thread_independent_and_conserves_mass() {
    let (a, da) = diffuse(1);
    for t in [2, 4, 8] {
        assert_eq!(diffuse(t), (a.clone(), da));
    }
    // 只有最左与最右区向外送出的量被丢弃，其余守恒。
    let total: i64 = a.iter().flatten().sum();
    let start: i64 = (1..=16).map(|i| 1000 * i).sum();
    assert!(
        da > 0 && total < start && total > start / 2,
        "{total} {start} {da}"
    );
}

#[test]
fn thread_budget_has_no_sim_cap_and_manual_overrides() {
    assert_eq!(ThreadBudget::auto(4).sim, 1);
    assert_eq!(ThreadBudget::auto(24).sim, 5);
    assert_eq!(ThreadBudget::auto(64).sim, 15);
    assert_eq!(ThreadMode::Auto.resolve(24), ThreadBudget::auto(24));
    let m = ThreadMode::Manual { sim: 12, chunks: 0 }.resolve(24);
    assert_eq!((m.sim, m.chunks), (12, 1));
}

#[test]
fn world_profile_round_trips_and_rejects_unknown_fields() {
    use mw_runtime::profile::{SimMode, WorldProfile};
    for p in [WorldProfile::stable(), WorldProfile::test()] {
        assert_eq!(WorldProfile::decode(&p.encode()), Ok(p));
    }
    let mut custom = WorldProfile::named("base:resource", SimMode::Test);
    custom.packs.insert("base:machine".into());
    custom.packs.insert("base:power".into());
    assert_eq!(WorldProfile::decode(&custom.encode()), Ok(custom));
    assert_eq!(
        WorldProfile::decode("base:stable").unwrap().sim,
        SimMode::Stable
    );
    let (old, preset) =
        WorldProfile::decode_legacy("base:stable sim=test preset=frontier").unwrap();
    assert_eq!(
        (old.sim, preset.as_deref()),
        (SimMode::Test, Some("frontier"))
    );
    assert_eq!(
        WorldProfile::decode_legacy("base:stable preset=")
            .unwrap()
            .1,
        None
    );
    assert!(!old.encode().contains("preset"));
    assert!(WorldProfile::decode("base:x sim=fast").is_err());
    assert!(WorldProfile::decode("base:x wat=1").is_err());
    assert!(WorldProfile::builtin("base:nope").is_none());
    assert!(SimMode::Test.sharded() && !SimMode::Stable.sharded());
}

#[test]
fn sim_pool_wraps_budget_and_attaches_to_module_set() {
    use mw_runtime::SimPool;
    let budget = ThreadMode::Manual { sim: 2, chunks: 3 }.resolve(8);
    let pool = SimPool::for_budget(budget).unwrap();
    assert_eq!(pool.threads(), 2);
    let mut vals = [1i32, 2, 3, 4];
    pool.par().each(&mut vals, |v| *v *= 2);
    assert_eq!(vals, [2, 4, 6, 8]);
    let mut set = ModuleSet::new();
    set.sim_pool(pool.clone());
    let world = set
        .build(WorldConfig {
            threads: pool.threads(),
            ..Default::default()
        })
        .unwrap();
    drop(world);
    let mut bad = ModuleSet::new();
    bad.sim_pool(pool);
    assert!(bad
        .build(WorldConfig {
            threads: 1,
            ..Default::default()
        })
        .is_err());
}
