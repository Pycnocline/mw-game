//! Mixed-factory parallel benchmark and equivalence verifier (#1080).
//! Measures `advance_to` vs `advance_parallel` at 1k / 10k / 100k machines with
//! item links, fluid links, thermal-style loads, and gated wells.
//! Usage:
//!   cargo run --release --locked -p mw-headless --example parallel_mixed -- \
//!     --sizes 1000,10000,100000 --threads 1,2,4 --steps 20 --warmup 5
#![forbid(unsafe_code)]

mod parallel_mixed {
    pub mod scene;
}

use mw_headless::Pages;
use parallel_mixed::scene::{build_scene, digest};
use rayon::ThreadPoolBuilder;
use std::time::Instant;

const STEP_MS: u64 = 50;

fn parse_list(v: &str) -> Vec<usize> {
    v.split(',').map(|s| s.parse().unwrap()).collect()
}

fn median(samples: &mut [u64]) -> f64 {
    samples.sort_unstable();
    samples[samples.len() / 2] as f64 / 1e6
}

fn main() -> Result<(), String> {
    let (mut sizes, mut threads) = (vec![1_000, 10_000, 100_000], vec![1, 2, 4]);
    let (mut steps, mut warmup, mut page) = (20usize, 5usize, 256usize);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut next = || {
            args.next()
                .ok_or_else(|| format!("missing value for {arg}"))
        };
        match arg.as_str() {
            "--sizes" => sizes = parse_list(&next()?),
            "--threads" => threads = parse_list(&next()?),
            "--steps" => steps = next()?.parse().map_err(|_| "bad steps")?,
            "--warmup" => warmup = next()?.parse().map_err(|_| "bad warmup")?,
            "--page" => page = next()?.parse().map_err(|_| "bad page")?,
            _ => return Err(format!("unknown arg {arg}")),
        }
    }
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    println!(
        "arch={} os={} cpus={cpus} steps={steps} warmup={warmup} page={page}",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    for n in sizes {
        let mut serial = build_scene(n);
        for i in 1..=warmup {
            serial.factory.tick_to(i as u64 * STEP_MS)?;
        }
        let mut s_ns = Vec::with_capacity(steps);
        for i in (warmup + 1)..=(warmup + steps) {
            let t0 = Instant::now();
            serial.factory.tick_to(i as u64 * STEP_MS)?;
            s_ns.push(t0.elapsed().as_nanos() as u64);
        }
        let (s_dig, s_med) = (digest(&serial), median(&mut s_ns));
        println!(
            "size={n:>6} mode=advance_to        threads=1 median_ms={s_med:.3} digest={s_dig:#018x}"
        );
        for &th in &threads {
            let pool = ThreadPoolBuilder::new()
                .num_threads(th)
                .build()
                .map_err(|e| e.to_string())?;
            let mut par = build_scene(n);
            for i in 1..=warmup {
                let st = pool.install(|| {
                    par.factory
                        .tick_to_parallel(i as u64 * STEP_MS, &Pages, page)
                })?;
                if st.fallback_solves != 0 {
                    return Err(format!(
                        "size={n} th={th} fallback_solves={}",
                        st.fallback_solves
                    ));
                }
            }
            let mut p_ns = Vec::with_capacity(steps);
            let mut fallbacks = 0u64;
            for i in (warmup + 1)..=(warmup + steps) {
                let t0 = Instant::now();
                let st = pool.install(|| {
                    par.factory
                        .tick_to_parallel(i as u64 * STEP_MS, &Pages, page)
                })?;
                p_ns.push(t0.elapsed().as_nanos() as u64);
                fallbacks += st.fallback_solves;
            }
            let (p_dig, p_med) = (digest(&par), median(&mut p_ns));
            println!(
                "size={n:>6} mode=advance_parallel  threads={th} median_ms={p_med:.3} speedup={:.2}x fallbacks={fallbacks} digest={p_dig:#018x}",
                s_med / p_med.max(1e-9)
            );
            if fallbacks != 0 || p_dig != s_dig {
                return Err(format!(
                    "mismatch size={n} th={th} fallbacks={fallbacks} serial={s_dig:#x} par={p_dig:#x}"
                ));
            }
        }
    }
    Ok(())
}
