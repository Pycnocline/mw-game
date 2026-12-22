//! 逐刻测量：固定预热刻数与采样刻数，每次启动只测一轮，原样输出每刻耗时。
//! 重复、绑核、分位数与回归判定由 `tools/` 下的脚本完成，这里不做统计。
//! 根与 `network/` 工作区各带一份内容相同的副本，由脚本测试核对一致。
use super::alloc;
use std::time::Instant;

/// 原始样本报告的格式名。
pub const FORMAT: &str = "mw-game/scale-samples/v1";
/// 全部场景共用的固定种子，写进报告。
pub const SEED: u64 = 42;
/// 每刻的游戏时间（毫秒）。
pub const TICK_MS: u64 = 50;

/// 一次测量的刻数安排。只按刻数计，不按墙钟时长自适应。
#[derive(Clone, Copy)]
pub struct Plan {
    /// 丢弃的预热刻数。
    pub warmup: usize,
    /// 采样刻数。
    pub ticks: usize,
    /// 为真时跳过分配计数轮（重复启动时计数轮只需一次）。
    pub time_only: bool,
}

/// 一个档位的原始结果。
pub struct Tier {
    /// 规模，单位见所属子系统。
    pub n: usize,
    /// 本档的刻数安排。
    pub plan: Plan,
    /// 建场景耗时。
    pub setup_ns: u64,
    /// 采样刻各自的耗时，按刻序排列。
    pub samples: Vec<u64>,
    /// 计数轮每刻分配次数、每刻分配字节、存活字节净变化；跳过计数轮时为空。
    pub allocs: Option<(f64, f64, i64)>,
    /// 末状态摘要，用于核对两轮、多次启动与前后版本的工作量一致。
    pub digest: u64,
}

/// 建场景。单独成函数，好让指令计数按函数名只数这一段。
#[inline(never)]
fn counted_build<S>(build: &impl Fn(usize) -> S, n: usize) -> S {
    build(n)
}

/// 推进一个采样刻，用途同上。预热刻与取摘要不经过这里，不计入。
#[inline(never)]
fn counted_step<S>(step: &mut impl FnMut(&mut S), scene: &mut S) {
    step(scene);
}

/// `build` 建场景，`step` 推进一刻，`digest` 取末状态摘要。
/// 摘要不计入耗时，也不计入分配次数。计时轮与计数轮各自重建场景。
pub fn tier<S>(
    n: usize,
    plan: Plan,
    build: impl Fn(usize) -> S,
    mut step: impl FnMut(&mut S),
    digest: impl Fn(&S) -> u64,
) -> Tier {
    let mut samples = Vec::with_capacity(plan.ticks);
    let start = Instant::now();
    let mut scene = counted_build(&build, n);
    let setup_ns = start.elapsed().as_nanos() as u64;
    (0..plan.warmup).for_each(|_| step(&mut scene));
    for _ in 0..plan.ticks {
        let start = Instant::now();
        counted_step(&mut step, &mut scene);
        samples.push(start.elapsed().as_nanos() as u64);
    }
    let end = digest(&scene);
    drop(scene);
    let allocs = (!plan.time_only).then(|| {
        alloc::start();
        let mut scene = build(n);
        (0..plan.warmup).for_each(|_| step(&mut scene));
        let before = alloc::read();
        (0..plan.ticks).for_each(|_| step(&mut scene));
        let after = alloc::stop();
        assert_eq!(end, digest(&scene), "计时轮与计数轮的末状态摘要不同");
        let per = |a: u64, b: u64| (a - b) as f64 / plan.ticks as f64;
        (
            per(after.allocs, before.allocs),
            per(after.bytes, before.bytes),
            after.live,
        )
    });
    Tier {
        n,
        plan,
        setup_ns,
        samples,
        allocs,
        digest: end,
    }
}

impl Tier {
    /// 本档的 JSON 对象。
    pub fn to_json(&self) -> String {
        let allocs = self.allocs.map_or(String::new(), |(count, bytes, live)| {
            format!(r#""allocs_per_step":{count},"bytes_per_step":{bytes},"live_bytes":{live},"#)
        });
        format!(
            r#"{{"n":{},"warmup":{},"ticks":{},"setup_ns":{},{allocs}"digest":"{:016x}","samples_ns":{:?}}}"#,
            self.n, self.plan.warmup, self.plan.ticks, self.setup_ns, self.digest, self.samples
        )
    }
}

/// 一个子系统的 JSON 对象。名称与说明为源码常量，不含需要转义的字符。
pub fn case_json(name: &str, unit: &str, note: &str, tiers: &[Tier]) -> String {
    let tiers: Vec<_> = tiers.iter().map(Tier::to_json).collect();
    format!(
        r#"{{"name":"{name}","unit":"{unit}","cap_note":"{note}","tiers":[{}]}}"#,
        tiers.join(",")
    )
}

/// 整份报告。`cpus` 为进程实际允许使用的核，用来核对绑核是否生效。
pub fn report_json(cases: &[String]) -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let cpus = status
        .lines()
        .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
        .map_or("", str::trim);
    format!(
        r#"{{"format":"{FORMAT}","seed":{SEED},"tick_ms":{TICK_MS},"cpus":"{cpus}","cases":[{}]}}"#,
        cases.join(",")
    )
}
