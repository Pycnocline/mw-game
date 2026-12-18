//! 无窗口世界运行器。对同一日志的运行结果只在标准输出报告，计时写到标准错误。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod args;
mod log;
mod scale;
mod wiring;

use args::Options;
use mw_mod_power::{PowerModule, PowerSnapshot};
use mw_runtime::{ModuleSet, World, WorldConfig};
use mw_save::{DirStore, WorldMeta};
use mw_world::Registry;
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

const TICK_MS: u32 = 50;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let Some(opts) = args::parse()? else {
        println!("{}", args::HELP);
        return Ok(());
    };
    if let Some(filter) = &opts.bench {
        if filter == "scale" {
            return scale::run();
        }
        return wiring::bench(filter, opts.threads);
    }
    let registry = Registry::new();
    let mut store = opts
        .load
        .as_ref()
        .map(|p| DirStore::open(p, &registry))
        .transpose()
        .map_err(|e| format!("打开存档失败，{e}"))?;
    let seed = store
        .as_ref()
        .map_or_else(|| opts.seed.unwrap_or(1), |s| s.meta().seed as u64);
    let mut modules = ModuleSet::new();
    modules.add(PowerModule::new(opts.strategy));
    if opts.gameplay {
        wiring::extend(&mut modules, opts.shards.as_deref())?;
    }
    for id in &opts.disabled {
        if !wiring::known(id, opts.gameplay) {
            return Err(format!("未装配的模块 {id}"));
        }
        modules.disable(id);
    }
    let mut world = modules
        .build(WorldConfig {
            seed,
            tick_ms: TICK_MS,
            threads: opts.threads,
        })
        .map_err(|e| format!("建局失败，{e:?}"))?;
    if let Some(input) = &mut store {
        let report = world.load(input).map_err(|e| format!("读档失败，{e:?}"))?;
        for name in report.kept_domains {
            println!("kept={name}");
        }
    }
    replay(&mut world, &opts)?;
    if let Some(dir) = &opts.save {
        let mut output = match store {
            Some(input) if opts.load.as_ref() == Some(dir) => input,
            _ => {
                let meta = WorldMeta {
                    seed: seed as i64,
                    ..WorldMeta::default()
                };
                DirStore::create(dir, &registry, meta).map_err(|e| format!("创建存档失败，{e}"))?
            }
        };
        world
            .save(&mut output)
            .map_err(|e| format!("写档失败，{e:?}"))?;
    }
    println!("seed={seed} now_ms={}", world.now_ms());
    if let Some((revision, snap)) = world.snapshot::<PowerSnapshot>() {
        println!(
            "power revision={revision} available={} requested={} granted={} delivered_mu={}",
            snap.available, snap.requested, snap.granted, snap.delivered
        );
    }
    println!("digest={:016x}", world.digest());
    Ok(())
}

fn replay(world: &mut World, opts: &Options) -> Result<(), String> {
    let first_step = world.now_ms() / u64::from(TICK_MS);
    let mut entries = log::read(opts.log.as_deref(), first_step)?
        .into_iter()
        .peekable();
    let mut timings = io::BufWriter::new(io::stderr().lock());
    for offset in 0..opts.steps {
        let step = first_step + offset;
        let start = Instant::now();
        while let Some(entry) = entries.next_if(|e| e.step == step) {
            world
                .submit(entry.command)
                .map_err(|e| format!("日志第 {} 行命令被拒绝，{e:?}", entry.line))?;
        }
        let report = world.step().map_err(|e| format!("推进失败，{e:?}"))?;
        let elapsed = start.elapsed().as_nanos();
        writeln!(
            timings,
            "step={step} elapsed_ns={elapsed} systems={} batches={} max_batch_ns={}",
            report.systems_run, report.batches, report.max_batch_ns
        )
        .map_err(|e| e.to_string())?;
    }
    timings.flush().map_err(|e| e.to_string())
}
