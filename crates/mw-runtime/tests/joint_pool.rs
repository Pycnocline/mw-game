//! 定时提交和步间命令必须借用同一个宿主线程池，并保持原有提交顺序。

use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, System, Wake, WorldConfig,
};
use rayon::ThreadPoolBuilder;
use std::sync::Arc;

const A: &str = "base:first";
const B: &str = "base:second";

#[derive(Clone, Copy)]
struct Counter(&'static str, u64);

impl Module for Counter {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, builder: &mut Builder) -> Result<(), BuildError> {
        builder.system(*self)
    }
}

impl System for Counter {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.0
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn snapshot(&self) -> u64 {
        self.1
    }
    fn command(&mut self, _: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        self.1 += u64::from(*bytes.first().ok_or("缺少增量")?);
        Ok(vec![])
    }
    fn save(&self) -> Vec<u8> {
        self.1.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        let value = u64::from_le_bytes(bytes.try_into().map_err(|_| "无效计数")?);
        Ok(Self(self.0, value))
    }
}

fn settle(a: &mut Counter, b: &mut Counter, now: u64) -> (bool, bool) {
    a.1 += now;
    b.1 += a.1;
    (true, true)
}

fn run(threads: usize, legacy: bool) -> u64 {
    let mut set = ModuleSet::new();
    set.add(Counter(A, 0)).add(Counter(B, 0));
    if legacy {
        set.coordinate(A, B, settle);
    } else {
        let host = (threads > 1).then(|| {
            let pool = Arc::new(
                ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()
                    .unwrap(),
            );
            let expected = Arc::downgrade(&pool);
            set.pool(pool);
            expected
        });
        set.coordinate_with_pool(A, B, move |a, b, now, pool| {
            assert_eq!(pool.is_some(), host.is_some());
            if let Some(pool) = pool {
                assert!(std::ptr::eq(pool, host.as_ref().unwrap().as_ptr()));
                pool.install(|| {
                    assert!(pool.current_thread_index().is_some());
                    settle(a, b, now)
                })
            } else {
                settle(a, b, now)
            }
        });
    }
    let mut world = set
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap();
    world.advance(57).unwrap();
    let mut cmd = RawCmd {
        player: 1,
        op: 1,
        target: B.into(),
        expected_revision: world.revision(B).unwrap(),
        payload: vec![],
    };
    let before = world.digest();
    assert!(world.submit(cmd.clone()).is_err());
    assert_eq!(world.digest(), before);
    cmd.payload.push(1);
    let receipt = world.submit(cmd.clone()).unwrap();
    assert_eq!(world.submit(cmd), Ok(receipt));
    assert_eq!(world.snapshot_of::<u64>(A), Some((2, &107)));
    assert_eq!(world.snapshot_of::<u64>(B), Some((2, &158)));
    world.advance(43).unwrap();
    assert_eq!(world.snapshot_of::<u64>(A), Some((3, &207)));
    assert_eq!(world.snapshot_of::<u64>(B), Some((3, &365)));
    world.digest()
}

#[test]
fn scheduled_and_between_ticks_borrow_host_pool() {
    let expected = run(1, true);
    for threads in [1, 2, 4] {
        assert_eq!(run(threads, false), expected);
    }
}
