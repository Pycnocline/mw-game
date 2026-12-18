//! 每次样本从同一进程内存档恢复，包括读档、提交、推进与摘要，不计线程池创建时间。
use super::{catalog, Scenario};
use mw_bench::{Case, Registry, RunConfig, Runner, SystemClock};
use mw_runtime::{MemoryStore, World};

struct Sample {
    case: Scenario,
    threads: usize,
}
struct Trial {
    case: Scenario,
    world: World,
    initial: MemoryStore,
}
impl Runner for Trial {
    fn run_once(&mut self) -> u64 {
        self.world
            .load(&mut self.initial)
            .expect("已校验的初始存档");
        self.case
            .apply(&mut self.world, false)
            .expect("已校验的操作");
        self.world.advance(self.case.ms).expect("已校验的时间段");
        self.world.digest()
    }
}
impl Case for Sample {
    fn name(&self) -> &str {
        self.case.name
    }
    fn params(&self) -> Vec<(String, i64)> {
        vec![
            ("threads".into(), self.threads as i64),
            ("game_ms".into(), self.case.ms as i64),
        ]
    }
    fn setup(&self) -> Box<dyn Runner> {
        let world = self.case.build(self.threads).expect("已校验的建局参数");
        let mut initial = MemoryStore::default();
        world.save(&mut initial).expect("进程内初始档");
        Box::new(Trial {
            world,
            initial,
            case: self.case,
        })
    }
}

pub(crate) fn bench(filter: &str, threads: usize) -> Result<(), String> {
    let mut reg = Registry::new();
    for case in catalog::catalog()
        .into_iter()
        .filter(|c| c.name.contains(filter))
    {
        let mut w = case.build(threads)?;
        case.apply(&mut w, false)?;
        w.advance(case.ms)
            .map_err(|e| format!("{} {e:?}", case.name))?;
        reg.register(Box::new(Sample { case, threads }))
            .map_err(|e| format!("登记失败 {e:?}"))?;
    }
    let cfg = RunConfig {
        warmup: 2,
        iters: 15,
        target_tps: None,
        duration_ms: 0,
    };
    let results = reg
        .run(filter, &cfg, &mut SystemClock::new())
        .map_err(|e| format!("基准失败 {e:?}"))?;
    if results.is_empty() {
        return Err("没有匹配的基准".into());
    }
    for r in results {
        println!(
            "{} threads={} median_ns={} p99_ns={} digest={:016x}",
            r.name, threads, r.stats.median_ns, r.stats.p99_ns, r.digest
        );
    }
    Ok(())
}
