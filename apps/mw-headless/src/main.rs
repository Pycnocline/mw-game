//! 无窗口世界运行器。对同一日志的运行结果只在标准输出报告，计时写到标准错误。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod args;
mod bridge;
mod diag;
mod hotspots;
mod log;
mod offline;
mod scale;
mod stress;
mod terrain;
mod wiring;
mod world_cli;

use args::Options;
use mw_mod_power::{PowerModule, PowerSnapshot};
use mw_runtime::{ModuleSet, World, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::Registry;
use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

const TICK_MS: u32 = 50;

fn main() -> ExitCode {
    mw_crashdump::run_helper_if_requested();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    if let Some(res) = world_cli::try_run() {
        return res;
    }
    let (diag, telemetry) = diag::init();
    let Some(opts) = args::parse()? else {
        println!("{}", args::HELP);
        #[cfg(feature = "stress")]
        println!("{}", args::STRESS_HELP);
        return Ok(());
    };
    if let Some(filter) = &opts.bench {
        if filter == "industry" {
            return wiring::industry::run();
        }
        if filter == "scale" {
            return scale::run();
        }
        return wiring::bench(filter, opts.threads);
    }
    let registry = Registry::new();
    let mut store = opts
        .load
        .as_ref()
        .map(|p| open_checked(p, &registry))
        .transpose()?;
    let seed = store
        .as_ref()
        .map_or_else(|| opts.seed.unwrap_or(1), |s| s.meta().seed as u64);
    let terrain = opts
        .gameplay
        .then(|| terrain::Terrain::open(seed, opts.load.as_deref(), store.as_ref()))
        .transpose()?;
    let mut modules = ModuleSet::new();
    modules.add(PowerModule::new(opts.strategy));
    if opts.gameplay {
        wiring::extend(&mut modules, opts.shards.as_deref(), terrain.as_ref())?;
    } else if opts.line {
        wiring::line(&mut modules);
    }
    for id in &opts.disabled {
        if !(wiring::known(id, opts.gameplay)
            || opts.line && matches!(id.as_str(), "base:machine" | "base:settle"))
        {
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
    diag.set_has_seed(opts.seed.is_some());
    diag.set_extra("world_tick_ms", &TICK_MS.to_string());
    diag.set_extra("world_threads", &opts.threads.to_string());
    diag.set_modules(wiring::mounted_ids(
        opts.gameplay,
        opts.line,
        &opts.disabled,
    ));
    hotspots::start(&telemetry, &opts);
    stress::start(&telemetry, &opts);
    world.set_telemetry(telemetry.clone());
    if let Some(input) = &mut store {
        let report = world.load(input).map_err(|e| format!("读档失败，{e:?}"))?;
        for name in report.kept_domains {
            println!("kept={name}");
        }
    }
    if let Some(t) = &terrain {
        t.import_home(&mut world)?;
    }
    let mut delivery_error = None;
    let replay_start = Instant::now();
    let first_tick = world.now_ms() / u64::from(TICK_MS);
    replay(&mut world, &opts, terrain.as_ref(), &mut delivery_error)?;
    stress::summary(
        &world,
        &telemetry,
        &opts,
        first_tick,
        replay_start.elapsed(),
    );
    if let Some(to) = opts.offline_to {
        offline::run(&mut world, to, opts.offline_budget)?;
    }
    deliver(&mut world, &opts, &mut delivery_error);
    if let Some(dir) = &opts.save {
        let mut output = match store {
            Some(input) if opts.load.as_ref() == Some(dir) => input,
            Some(input) if terrain.is_some() => input
                .fork_terrain(dir, terrain.as_ref().expect("地形已装配").blocks())
                .map_err(|e| format!("另存地形失败，{e}"))?,
            _ => {
                let meta = WorldMeta {
                    seed: seed as i64,
                    ..WorldMeta::default()
                };
                let (blocks, meta) = terrain
                    .as_ref()
                    .map_or((&registry, meta), |t| (t.blocks(), t.metadata()));
                DirStore::create(dir, blocks, meta).map_err(|e| format!("创建存档失败，{e}"))?
            }
        };
        output.begin_batch();
        let res = (|| -> Result<(), String> {
            world
                .save(&mut output)
                .map_err(|e| format!("写档失败，{e:?}"))?;
            if let Some(t) = &terrain {
                t.save(&world, &mut output, dir)?;
            }
            output.flush().map_err(|e| format!("写档失败，{e}"))?;
            Ok(())
        })();
        if res.is_err() {
            output.abort_batch();
        }
        res?;
    }
    if let Some(t) = &terrain {
        t.report(&world);
    }
    println!("seed={seed} now_ms={}", world.now_ms());
    if let Some((revision, snap)) = world.snapshot::<PowerSnapshot>() {
        println!(
            "power revision={revision} available={} requested={} granted={} delivered_mu={}",
            snap.available, snap.requested, snap.granted, snap.delivered
        );
    }
    if let Some((_, line)) = world.snapshot::<mw_mod_machine::MachineSnapshot>() {
        for m in &line.machines {
            println!(
                "machine={},{},{} input={} output={} progress_ms={:?} eta_ms={:?} energy_mu={}",
                m.pos.x,
                m.pos.y,
                m.pos.z,
                m.input_total,
                m.output_total,
                m.progress_ms,
                m.eta_ms,
                m.energy_used
            );
        }
    }
    hotspots::finish(&telemetry, &opts)?;
    println!("digest={:016x}", world.digest());
    if let Some(message) = delivery_error {
        return Err(message);
    }
    if let Some(port) = opts.console {
        bridge::serve(&world, port)?;
    }
    Ok(())
}

fn open_checked(path: &std::path::Path, registry: &Registry) -> Result<DirStore, String> {
    let targets = mw_migrate::current_targets();
    let fs = mw_migrate::DirFs::new(path);
    match mw_migrate::needs_upgrade(&fs, &targets) {
        Ok(false) => {}
        Ok(true) => {
            if let Ok(view) = mw_migrate::probe(&fs, &targets) {
                let has_journal = view
                    .files
                    .iter()
                    .any(|f| f.kind == mw_migrate::FileKind::Journal);
                let has_old_version = view.files.iter().any(|f| {
                    let Some(scope) = f.kind.scope() else {
                        return false;
                    };
                    let target = match scope {
                        mw_migrate::Scope::Meta => Some(targets.meta),
                        mw_migrate::Scope::Region => Some(targets.region),
                        mw_migrate::Scope::State(id) => targets.states.get(&id).copied(),
                    };
                    matches!((f.version, target), (Some(v), Some(t)) if v < t)
                });
                if has_journal || has_old_version {
                    return Err("存档格式需要升级或恢复，请先执行迁移再加载".into());
                }
            }
        }
        Err(refusal) => return Err(format!("存档无法打开：{refusal:?}")),
    }
    let store = DirStore::open(path, registry).map_err(|e| format!("打开存档失败，{e}"))?;
    let table = mw_worldgen::dimension::read_table(&store.meta().records, store.meta().spawn)
        .map_err(|e| format!("存档生成器版本无效，{e}"))?;
    for dim in &table {
        if !matches!(dim.pin.version, 1 | 2) {
            return Err(format!("不支持的世界生成器版本：{}", dim.pin.version));
        }
    }
    Ok(store)
}

fn deliver(world: &mut World, opts: &Options, error: &mut Option<String>) {
    if error.is_none() {
        if let Some(dir) = &opts.bridge_dir {
            *error = bridge::deliver(world, dir).err();
        }
    }
}

fn replay(
    world: &mut World,
    opts: &Options,
    terrain: Option<&terrain::Terrain>,
    delivery_error: &mut Option<String>,
) -> Result<(), String> {
    let first_step = world.now_ms() / u64::from(TICK_MS);
    let mut entries = log::read(opts.log.as_deref(), first_step)?
        .into_iter()
        .peekable();
    let mut timings = io::BufWriter::new(io::stderr().lock());
    for offset in 0..opts.steps.saturating_mul(u64::from(opts.time_scale)) {
        let step = first_step + offset;
        let start = Instant::now();
        while let Some(entry) = entries.next_if(|e| e.step == step) {
            if let Some(t) = terrain {
                t.prepare(world, &entry.command)?;
            }
            let receipt = world
                .submit(entry.command.clone())
                .map_err(|e| format!("日志第 {} 行命令被拒绝，{e:?}", entry.line))?;
            if let Some(t) = terrain {
                t.follow_up(world, &entry.command, &receipt)?;
            }
        }
        let report = world.step().map_err(|e| format!("推进失败，{e:?}"))?;
        deliver(world, opts, delivery_error);
        let elapsed = start.elapsed().as_nanos();
        writeln!(
            timings,
            "step={step} elapsed_ns={elapsed} systems={} batches={} max_batch_ns={}",
            report.systems_run, report.batches, report.max_batch_ns
        )
        .map_err(|e| e.to_string())?;
    }
    if let (Some(to), Some(next)) = (opts.offline_to, entries.peek()) {
        if next.step.saturating_mul(u64::from(TICK_MS)) < to {
            return Err(format!("离线区间包含尚未回放的命令，第 {} 行", next.line));
        }
    }
    timings.flush().map_err(|e| e.to_string())
}
