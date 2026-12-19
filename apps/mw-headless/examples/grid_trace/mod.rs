//! 只在基准计时，记录每轮分页任务从发出到全部返回的墙钟时间。
use super::Workload;
use mw_headless::Pages;
use mw_machine::{MachineView, Plant};
use mw_power::PageExecutor;
use rayon::ThreadPool;
use std::sync::Mutex;
use std::time::Instant;

pub(super) struct Trace(Mutex<Vec<u128>>);

impl Trace {
    pub(super) fn new() -> Self {
        Self(Mutex::new(Vec::with_capacity(8)))
    }

    pub(super) fn finish(self) -> String {
        self.0
            .into_inner()
            .unwrap()
            .iter()
            .map(u128::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }

    fn timed<T>(&self, operation: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = operation();
        self.0.lock().unwrap().push(start.elapsed().as_nanos());
        result
    }
}

impl PageExecutor for Trace {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        self.timed(|| Pages.for_each(data, page_size, f));
    }

    fn generate<T: Send, F: Fn(usize) -> T + Sync + Send>(
        &self,
        len: usize,
        page_size: usize,
        f: F,
    ) -> Vec<T> {
        self.timed(|| Pages.generate(len, page_size, f))
    }
}

const BASE: u64 = 16_777_619;
const READ_PAGE: usize = 512;

/// 按机器编号依次混合四项读数，手算核验用同一顺序。
pub(super) fn mix(sum: u64, energy: u64, input: u32, output: u32, remaining: u64) -> u64 {
    [energy, u64::from(input), u64::from(output), remaining]
        .into_iter()
        .fold(sum, |acc, value| acc.wrapping_mul(BASE).wrapping_add(value))
}

fn read(plant: &Plant, ids: std::ops::Range<usize>) -> u64 {
    ids.fold(0, |sum, id| {
        let machine = plant.machine(id);
        mix(
            sum,
            machine.energy_used(),
            machine.input.count(1),
            machine.output.count(2),
            machine.remaining_batches(),
        )
    })
}

// 每台机器依次追加四个值。拼接右片时先将左片乘以 BASE 的右片项数次方。
// 保留末片的实际长度，按片号归并后的值与整段顺序扫描相同。
fn parallel_read(plant: &Plant) -> u64 {
    let len = plant.next_machine_id();
    let pages = Pages.generate(len.div_ceil(READ_PAGE), 1, |page| {
        let start = page * READ_PAGE;
        let end = (start + READ_PAGE).min(len);
        (end - start, read(plant, start..end))
    });
    pages.into_iter().fold(0u64, |sum, (rows, partial)| {
        sum.wrapping_mul(BASE.wrapping_pow(4 * rows as u32))
            .wrapping_add(partial)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scan {
    Skip,
    Serial,
    Parallel,
}

impl Scan {
    pub(super) fn select(&mut self, mode: Self) {
        assert!(
            *self == Self::Serial || *self == mode,
            "--skip-scan and --parallel-scan are mutually exclusive"
        );
        *self = mode;
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Serial => "true",
            Self::Skip => "false",
            Self::Parallel => "parallel",
        }
    }
}

pub(super) struct Timing {
    setup_ns: u128,
    ns: u128,
    scan_ns: u128,
    pub(super) checksum: Option<u64>,
}

impl Timing {
    // 保留推进计时的原有边界。额外读取在完整对照之前结束。
    fn finish(plant: &Plant, setup_ns: u128, ns: u128, scan: Scan) -> Self {
        let mut timing = Self {
            setup_ns,
            ns,
            scan_ns: 0,
            checksum: None,
        };
        if scan != Scan::Skip {
            let start = Instant::now();
            let sum = if scan == Scan::Parallel {
                parallel_read(plant)
            } else {
                read(plant, 0..plant.next_machine_id())
            };
            timing.scan_ns = start.elapsed().as_nanos();
            timing.checksum = Some(sum);
        }
        timing
    }

    fn advance_scan_ns(&self) -> u128 {
        self.ns + self.scan_ns
    }
}

impl std::fmt::Display for Timing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ns={} setup_ns={} scan_ns={} advance_scan_ns={} checksum={}",
            self.ns,
            self.setup_ns,
            self.scan_ns,
            self.advance_scan_ns(),
            self.checksum
                .map_or_else(|| "off".to_owned(), |sum| sum.to_string())
        )
    }
}

pub(super) fn baseline(case: &Workload, start_ms: u64, scan: Scan) -> Plant {
    let scan = if scan == Scan::Parallel {
        Scan::Serial
    } else {
        scan
    };
    let setup = Instant::now();
    let mut plant = case.build();
    if start_ms > 0 {
        plant.advance_to(start_ms).unwrap();
    }
    let setup_ns = setup.elapsed().as_nanos();
    let start = Instant::now();
    plant.advance_to(case.target_ms).unwrap();
    let timing = Timing::finish(&plant, setup_ns, start.elapsed().as_nanos(), scan);
    case.verify(&plant, None, timing.checksum);
    println!("baseline algorithm=event threads=1 {timing}");
    plant
}

pub(super) fn sample(
    case: &Workload,
    start_ms: u64,
    page_size: usize,
    pool: &ThreadPool,
    round: usize,
    phase: &str,
    scan: Scan,
) -> (Plant, Timing) {
    let setup = Instant::now();
    let mut plant = case.build();
    let mut setup_ns = setup.elapsed().as_nanos();
    let threads = pool.current_num_threads();
    pool.install(|| {
        if start_ms > 0 {
            let window = Instant::now();
            plant.advance_parallel(start_ms, &Pages, page_size).unwrap();
            setup_ns += window.elapsed().as_nanos();
        }
        let timer = Trace::new();
        let start = Instant::now();
        let stats = plant.advance_parallel(case.target_ms, &timer, page_size).unwrap();
        let timing = Timing::finish(&plant, setup_ns, start.elapsed().as_nanos(), scan);
        assert_eq!(stats.fallback_solves, 0);
        assert_eq!(stats.radial_solves, 0);
        assert_eq!(stats.star_solves, u64::from(start_ms == 0) + u64::from(case.target_ms == 60_000));
        println!(
            "{phase} round={round} threads={threads} {timing} star_solves={} fallback_solves={} skipped_ms={} pages_ns={}",
            stats.star_solves, stats.fallback_solves, stats.skipped_ms, timer.finish()
        );
        (plant, timing)
    })
}

pub(super) fn summarize(samples: [Vec<Timing>; 4]) {
    let mut single = 0.0;
    for (times, threads) in samples.iter().zip(super::THREADS) {
        let stats = |field: fn(&Timing) -> u128| {
            let mut values: Vec<_> = times.iter().map(field).collect();
            values.sort_unstable();
            let n = values.len();
            let median = (values[(n - 1) / 2] + values[n / 2]) as f64 / 2.0;
            (values[0], median, values[n - 1])
        };
        let (min, median, max) = stats(|t| t.ns);
        if threads == 1 {
            single = median;
        }
        let speedup = single / median;
        println!(
            "summary threads={threads} min_ns={min} median_ns={median} max_ns={max} speedup={speedup:.3} efficiency={:.3} median_setup_ns={} median_scan_ns={} median_advance_scan_ns={}",
            speedup / threads as f64, stats(|t| t.setup_ns).1, stats(|t| t.scan_ns).1, stats(Timing::advance_scan_ns).1
        );
    }
}
