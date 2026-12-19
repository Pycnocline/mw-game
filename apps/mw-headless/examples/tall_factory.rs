//! 同一座高层工厂按机器编号和区块位置读取，比较两种顺序下的推进与全量读取。
//! cargo run --release --locked -p mw-headless --example tall_factory -- --help
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod production_read;
mod tall_factory {
    pub(super) mod site;
}

use mw_headless::Pages;
use mw_machine::ProductionRow;
use production_read::{mix, parallel_read, rows_sum, READ_PAGE};
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::borrow::Cow;
use std::time::Instant;
use tall_factory::site::{Owner, Site, COUNT, TARGET};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Binding {
    Direct,
    Cached,
    Exchange,
    Recheck,
}

const THREADS: [usize; 4] = [1, 2, 4, 8];
const WARMUPS: usize = 2;
const PAGE: usize = 512;

fn spatial_sum(rows: &[ProductionRow], by_chunk: &[u32]) -> u64 {
    parallel_read(by_chunk.len(), |range| {
        by_chunk[range].iter().fold(0, |sum, &id| {
            let row = &rows[id as usize];
            mix(
                sum,
                row.energy_used,
                row.input,
                row.output,
                row.remaining_batches,
            )
        })
    })
}

fn timed(f: impl FnOnce() -> u64) -> (u64, u128) {
    let start = Instant::now();
    let digest = f();
    (digest, start.elapsed().as_nanos())
}

struct Sample {
    setup: u128,
    advance: u128,
    snapshot: u128,
    spatial: u128,
    by_id: u128,
    checksum: u64,
    id_checksum: u64,
}

impl Sample {
    fn total(&self) -> u128 {
        self.advance + self.spatial
    }

    fn id_total(&self) -> u128 {
        self.advance + self.by_id
    }

    fn report(&self, round: usize, threads: usize, spatial_first: bool) {
        let phase = if round <= WARMUPS { "warmup" } else { "sample" };
        let n = if round <= WARMUPS {
            round
        } else {
            round - WARMUPS
        };
        println!(
            "{phase} round={n} threads={threads} spatial_first={spatial_first} setup_ns={} ns={} snapshot_ns={} scan_ns={} advance_scan_ns={} id_scan_ns={} id_advance_scan_ns={} checksum={} id_checksum={}",
            self.setup, self.advance, self.snapshot, self.spatial, self.total(),
            self.by_id, self.id_total(), self.checksum, self.id_checksum
        );
    }
}

fn measure(
    pool: &ThreadPool,
    powered: usize,
    cold: bool,
    spatial_first: bool,
    binding: Binding,
    reference: &Site,
) -> Sample {
    let setup = Instant::now();
    let mut site = Site::build(powered);
    let mut owner = (binding != Binding::Direct).then(|| {
        Owner::new(
            &site,
            binding == Binding::Recheck,
            binding == Binding::Cached,
        )
    });
    let sample = pool.install(|| {
        if let Some(owner) = &owner {
            owner.bind(&mut site.plant);
        }
        if !cold {
            let initial = site.plant.advance_parallel(1, &Pages, PAGE).unwrap();
            assert_eq!(initial.star_solves, 1);
            assert_eq!(initial.fallback_solves, 0);
        }
        if let Some(owner) = &mut owner {
            owner.swap(&mut site.plant);
        }
        let setup = setup.elapsed().as_nanos();
        let start = Instant::now();
        if let Some(owner) = &mut owner {
            owner.bind(&mut site.plant);
            owner.swap(&mut site.plant);
        }
        let stats = site.plant.advance_parallel(TARGET, &Pages, PAGE).unwrap();
        if let Some(owner) = &mut owner {
            owner.swap(&mut site.plant);
        }
        let advance = start.elapsed().as_nanos();
        let start = Instant::now();
        let rows = site
            .plant
            .production_snapshot_parallel(1, 2, &Pages, READ_PAGE);
        let snapshot = start.elapsed().as_nanos();

        // 两组共享同一份快照。轮换先后顺序，分别计入一次快照获取。
        let spatial = || spatial_sum(&rows, &site.by_chunk);
        let by_id = || rows_sum(&rows);
        let ((checksum, spatial), (id_checksum, by_id)) = if spatial_first {
            (timed(spatial), timed(by_id))
        } else {
            let first = timed(by_id);
            (timed(spatial), first)
        };

        assert_eq!(
            stats.star_solves,
            u64::from(cold || binding == Binding::Recheck)
        );
        assert_eq!(stats.fallback_solves, 0);
        assert!(matches!(rows, Cow::Borrowed(_)));
        assert_eq!(rows.len(), COUNT);
        Sample {
            setup,
            advance,
            snapshot,
            spatial: snapshot + spatial,
            by_id: snapshot + by_id,
            checksum,
            id_checksum,
        }
    });
    if let Some(owner) = &mut owner {
        owner.swap(&mut site.plant);
    }
    assert_eq!(
        (sample.checksum, sample.id_checksum),
        site.verify(powered, Some(reference))
    );
    sample
}

fn median(samples: &[Sample], field: fn(&Sample) -> u128) -> f64 {
    let mut values: Vec<_> = samples.iter().map(field).collect();
    values.sort_unstable();
    let n = values.len();
    (values[(n - 1) / 2] + values[n / 2]) as f64 / 2.0
}

fn run(powered: usize, cold: bool, binding: Binding, rounds: usize, pools: &[ThreadPool; 4]) {
    let supply = if powered == COUNT { "full" } else { "limited" };
    println!(
        "case supply={supply} machines={COUNT} powered={powered} start_ms={} target_ms={TARGET} page_size={PAGE} rounds={rounds} warmup_rounds={WARMUPS} chunks=25600 x=640 z=512 y=320 branches=100 binding={binding:?}",
        u64::from(!cold)
    );
    let mut reference = Site::build(powered);
    if !cold {
        reference.plant.advance_to(1).unwrap();
    }
    reference.plant.advance_to(TARGET).unwrap();
    let (checksum, id_checksum) = reference.verify(powered, None);
    println!("baseline event_check=passed checksum={checksum} id_checksum={id_checksum}");

    let mut groups: [Vec<Sample>; 4] = Default::default();
    for round in 1..=rounds + WARMUPS {
        for i in 0..THREADS.len() {
            let index = if round % 2 == 0 {
                THREADS.len() - 1 - i
            } else {
                i
            };
            let spatial_first = (round + index) % 2 == 1;
            let sample = measure(
                &pools[index],
                powered,
                cold,
                spatial_first,
                binding,
                &reference,
            );
            sample.report(round, THREADS[index], spatial_first);
            if round > WARMUPS {
                groups[index].push(sample);
            }
        }
    }

    let serial = median(&groups[0], Sample::total);
    let id_serial = median(&groups[0], Sample::id_total);
    for (threads, samples) in THREADS.into_iter().zip(&groups) {
        let total = median(samples, Sample::total);
        let id_total = median(samples, Sample::id_total);
        println!(
            "summary threads={threads} median_advance_scan_ns={total} advance_scan_speedup={:.3} median_id_advance_scan_ns={id_total} id_advance_scan_speedup={:.3} median_setup_ns={} median_ns={} median_scan_ns={} median_id_scan_ns={}",
            serial / total, id_serial / id_total, median(samples, |s| s.setup),
            median(samples, |s| s.advance), median(samples, |s| s.spatial),
            median(samples, |s| s.by_id)
        );
    }
}

fn main() {
    let (mut cold, mut rounds) = (false, 7_usize);
    let mut binding = Binding::Direct;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--cold" => cold = true,
            "--cached" | "--exchange" | "--recheck" => {
                assert_eq!(binding, Binding::Direct, "select only one binding mode");
                binding = if arg == "--cached" {
                    Binding::Cached
                } else if arg == "--exchange" {
                    Binding::Exchange
                } else {
                    Binding::Recheck
                };
            }
            "--rounds" => rounds = args.next().unwrap().parse().unwrap(),
            "--help" | "-h" => {
                println!("tall_factory [--cold | --cached | --exchange | --recheck] [--rounds 7]");
                println!("同网十万台，满供和限供。默认从 1 ms 起算，--cold 从首次配电起算。");
                println!(
                    "主指标按区块和局部格序读取，id_ 前缀按编号读取。两组共用同一次推进和快照。"
                );
                println!("--cached 复用未变的端口表，并校验原电网是否完整归还。");
                println!("--exchange 含重复绑定与原网归还，--recheck 每次使配电失效作为对照。");
                println!("准备时间含注册和空间排序。不含逐格地形、电缆重建或磁盘读写。");
                return;
            }
            _ => panic!("unknown option {arg}"),
        }
    }
    assert!(rounds > 0);
    assert!(
        !cold || binding == Binding::Direct,
        "grid exchange requires a warm start"
    );
    let pools = THREADS.map(|n| ThreadPoolBuilder::new().num_threads(n).build().unwrap());
    for powered in [COUNT, COUNT * 3 / 4] {
        run(powered, cold, binding, rounds, &pools);
    }
}
