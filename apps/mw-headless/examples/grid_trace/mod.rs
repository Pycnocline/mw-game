//! 只在基准计时，记录每轮分页任务从发出到全部返回的墙钟时间。
use super::production_read::{mix, parallel_read, rows_sum};
use super::Workload;
use mw_headless::Pages;
use mw_machine::{MachineView, Plant};
use mw_power::PageExecutor;
use rayon::ThreadPool;
use std::borrow::Cow;
use std::ops::Range;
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

fn read(plant: &Plant, ids: Range<usize>) -> u64 {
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scan {
    Skip,
    Serial,
    Parallel,
    Native,
    State,
}

impl Scan {
    pub(super) fn select(&mut self, mode: Self) {
        assert!(
            *self == Self::Serial || *self == mode,
            "--skip-scan, --parallel-scan, --native-scan and --state-scan are mutually exclusive"
        );
        *self = mode;
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Serial => "true",
            Self::Skip => "false",
            Self::Parallel => "parallel",
            Self::Native => "native",
            Self::State => "state",
        }
    }
}

pub(super) struct Timing {
    setup_ns: u128,
    ns: u128,
    scan_ns: u128,
    snapshot: &'static str,
    pub(super) checksum: Option<u64>,
}

impl Timing {
    // 保留推进计时的原有边界。额外读取在完整对照之前结束。
    fn finish(plant: &Plant, setup_ns: u128, ns: u128, scan: Scan) -> Self {
        let mut timing = Self {
            setup_ns,
            ns,
            scan_ns: 0,
            snapshot: "none",
            checksum: None,
        };
        if scan != Scan::Skip {
            let start = Instant::now();
            let len = plant.next_machine_id();
            let sum = match scan {
                Scan::State => {
                    timing.snapshot = "save";
                    parallel_read(len, |ids| {
                        ids.fold(0, |sum, id| {
                            // 导出完整机器记录，逐条消费并释放，保留与其余模式相同的核对口径。
                            let state = std::hint::black_box(plant.machine_state(id));
                            let stock = |slots: &[mw_machine::SlotState], item| {
                                slots.iter().find(|s| s.item == item).map_or(0, |s| s.count)
                            };
                            mix(
                                sum,
                                state.energy_used,
                                stock(&state.input, 1),
                                stock(&state.output, 2),
                                state.order.as_ref().map_or(0, |o| o.remaining),
                            )
                        })
                    })
                }
                Scan::Native => {
                    // 快照的获取、回退分配、分片读取与释放都计入扫描。
                    let rows = plant.production_snapshot_parallel(
                        1,
                        2,
                        &Pages,
                        super::production_read::READ_PAGE,
                    );
                    assert_eq!(rows.len(), len);
                    timing.snapshot = match &rows {
                        Cow::Borrowed(_) => "borrowed",
                        Cow::Owned(_) => "owned",
                    };
                    rows_sum(&rows)
                }
                Scan::Parallel => parallel_read(len, |ids| read(plant, ids)),
                Scan::Serial => read(plant, 0..len),
                Scan::Skip => unreachable!(),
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
            "ns={} setup_ns={} scan_ns={} advance_scan_ns={} advance_scan_s={:.9} snapshot={} checksum={}",
            self.ns,
            self.setup_ns,
            self.scan_ns,
            self.advance_scan_ns(),
            self.advance_scan_ns() as f64 / 1e9,
            self.snapshot,
            self.checksum
                .map_or_else(|| "off".to_owned(), |sum| sum.to_string())
        )
    }
}

pub(super) fn baseline(case: &Workload, start_ms: u64, scan: Scan) -> Plant {
    let scan = if matches!(scan, Scan::Parallel | Scan::Native | Scan::State) {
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
    let mut single_total = 0.0;
    for (times, threads) in samples.iter().zip(super::THREADS) {
        let stats = |field: fn(&Timing) -> u128| {
            let mut values: Vec<_> = times.iter().map(field).collect();
            values.sort_unstable();
            let n = values.len();
            let median = (values[(n - 1) / 2] + values[n / 2]) as f64 / 2.0;
            (values[0], median, values[n - 1])
        };
        let (min, median, max) = stats(|t| t.ns);
        // 先在每轮内合计推进和读取，再取中位数。
        let total = stats(Timing::advance_scan_ns).1;
        if threads == 1 {
            single = median;
            single_total = total;
        }
        let speedup = single / median;
        let total_speedup = single_total / total;
        println!(
            "summary threads={threads} median_advance_scan_ns={total} advance_scan_speedup={total_speedup:.3} advance_scan_efficiency={:.3} min_ns={min} median_ns={median} max_ns={max} speedup={speedup:.3} efficiency={:.3} median_setup_ns={} median_scan_ns={}",
            total_speedup / threads as f64, speedup / threads as f64, stats(|t| t.setup_ns).1, stats(|t| t.scan_ns).1
        );
    }
}

#[test]
fn native_tail_matches_guards_when_waiting_machines_start() {
    let case = Workload {
        machines: 513,
        powered: 384,
        target_ms: 60_000,
    };
    let reference = baseline(&case, 1, Scan::Serial);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let (plant, timing) = sample(&case, 1, 128, &pool, 1, "check", Scan::Native);
    assert_eq!(timing.snapshot, "owned");
    assert_eq!(timing.checksum, Some(read(&reference, 0..case.machines)));
    let rows = plant.production_snapshot(1, 2);
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(row.id, index);
        assert_eq!(row.next_seq, if index < case.powered { 60 } else { 1 });
    }
    case.verify(&plant, Some(&reference), timing.checksum);
}
