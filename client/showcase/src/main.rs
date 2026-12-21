//! `mw-showcase`：生成展示测试世界。
//!
//! ```text
//! mw-showcase --out DIR [--seed N] [--run-ms MS] [--commit TEXT] [--mega N]
//! mw-showcase --check-coverage
//! ```
//! 生成结果：`DIR/world/` 是可直接拖进游戏 `worlds/` 目录的存档，`DIR/ZONES.md` 是分区说明。
//! 任一单元验证失败或存在未覆盖的玩法包时以非零状态退出。

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_showcase::{
    apiary, coverage, ctx, disposal, drawers, factory, fauna, fluid_cells, garden, kiln, lines,
    mega, plants, reactors, report, routing, smelting, sorting, vacuum, vault, wells,
};
use mw_stream::StreamConfig;
use mw_worldgen::FLAT_PRESET;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str =
    "mw-showcase --out DIR [--seed N] [--run-ms MS] [--commit TEXT] [--mega N] | --check-coverage";

struct Opts {
    out: Option<PathBuf>,
    seed: i64,
    run_ms: u64,
    commit: String,
    check_only: bool,
    mega: usize,
}

fn parse() -> Result<Opts, String> {
    let mut o = Opts {
        out: None,
        seed: 1,
        run_ms: 30_000,
        commit: "本地".into(),
        check_only: false,
        mega: mega::DEFAULT_TARGET,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} 缺少参数"));
        match flag.as_str() {
            "--out" => o.out = Some(value()?.into()),
            "--seed" => o.seed = value()?.parse().map_err(|_| "--seed 需要整数")?,
            "--run-ms" => o.run_ms = value()?.parse().map_err(|_| "--run-ms 需要整数")?,
            "--commit" => o.commit = value()?,
            "--mega" => o.mega = value()?.parse().map_err(|_| "--mega 需要整数")?,
            "--check-coverage" => o.check_only = true,
            _ => return Err(format!("未知参数 {flag}\n{USAGE}")),
        }
    }
    Ok(o)
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 3,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn open(dir: &std::path::Path, seed: i64) -> Result<VoxelGame, String> {
    let mut game = VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        seed,
        cfg(),
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )?;
    // 区块被换出时只交给写盘线程，不在每一帧里等 fsync；`save` 仍会等落盘。
    game.set_background_save()?;
    Ok(game)
}

fn run() -> Result<bool, String> {
    let o = parse()?;
    let packs = PackConfig::default();
    let cov = coverage::check(&packs)?;
    for (id, why) in &cov.pending {
        println!("pending {id}：{why}");
    }
    for id in &cov.missing {
        println!("FAIL 玩法包 {id} 没有展示分区，也没有登记暂缓（client/showcase/pending.txt）");
    }
    for id in &cov.stale {
        println!("FAIL pending.txt 里的 {id} 已有分区或已不存在，请删掉这一行");
    }
    if o.check_only || !cov.ok() {
        return Ok(cov.ok());
    }
    let out = o.out.ok_or(USAGE)?;
    let world = out.join("world");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let t0 = std::time::Instant::now();
    let timing = std::env::var_os("MW_SHOWCASE_TIMING").is_some();
    let lap = |n: &str| {
        if timing {
            eprintln!("阶段 {n} {:.1}s", t0.elapsed().as_secs_f32());
        }
    };
    let mut game = open(&world, o.seed)?;
    ctx::hover(&mut game);
    lap("open");
    let (mut zone, placed) = factory::build(&mut game, o.run_ms)?;
    let saved: std::collections::BTreeMap<i32, u32> = placed
        .iter()
        .map(|(c, at)| (at.z, factory::outputs(&mut game, c, *at).values().sum()))
        .collect();
    lap("factory");
    let (mut yard, plots) = garden::build(&mut game)?;
    garden::grow(&mut game);
    yard.lines.extend(garden::verify(&mut game, &plots, "")?);
    let (mut ranch, cows) = fauna::ranch(&mut game)?;
    ranch.lines.extend(fauna::verify(&mut game, &cows, "")?);
    let (mut range, mobs) = fauna::range(&mut game)?;
    range.lines.extend(fauna::verify(&mut game, &mobs, "")?);
    let mut fluids = fluid_cells::build(&mut game)?;
    let mut bees = apiary::build(&mut game)?;
    let mut cabinets = drawers::build(&mut game)?;
    let (mut field, pump) = wells::build(&mut game, o.seed)?;
    let (mut belt, belts) = lines::build(&mut game)?;
    let mut sorter = sorting::build(&mut game)?;
    let mut router = routing::build(&mut game)?;
    let bin = disposal::build(&mut game)?;
    let sink = disposal::sink(&mut game)?;
    let mut locked = mw_showcase::locks::build(&mut game)?;
    let mut frequency = mw_showcase::frequency::build(&mut game)?;
    let mut collector = vacuum::build(&mut game)?;
    let mut oven = kiln::build(&mut game)?;
    let mut foundry = smelting::build(&mut game)?;
    let mut disks = vault::build(&mut game)?;
    let mut burners = plants::build(&mut game)?;
    let mut atoms = reactors::build(&mut game)?;
    let mut particles = mw_showcase::endgame::build(&mut game)?;
    let mut spells = mw_showcase::magic::build(&mut game)?;
    lap("zones");
    let (mut big, mods) = mega::build(&mut game, o.mega, mega::WARM_MS)?;
    big.lines.push(mega::census_line(&mut game, &mods));
    lap("mega");
    mega::top_up(&mut game, &mods);
    game.save()?;
    lap("save1");
    drop(game);
    let mut game = open(&world, o.seed)?;
    lap("reopen");
    ctx::hover(&mut game);
    for (cell, at) in &placed {
        ctx::goto(&mut game, *at)?;
        let kept: u32 = factory::outputs(&mut game, cell, *at).values().sum();
        let total = saved.get(&at.z).copied().unwrap_or(0);
        zone.lines.push(if kept >= total && total > 0 {
            format!("ok 读档后保留 {} 的产出 {kept}", cell.station)
        } else {
            format!(
                "FAIL 读档后 {} 的产出丢失（存前 {total}，读回 {kept}）",
                cell.station
            )
        });
        if let Some(ind) = game.industry() {
            factory::stock(ind, cell, *at);
        }
    }
    let before: Vec<u32> = placed
        .iter()
        .map(|(c, at)| factory::outputs(&mut game, c, *at).values().sum())
        .collect();
    ctx::advance_ms(&mut game, 20_000);
    for ((cell, at), b) in placed.iter().zip(&before) {
        let line = factory::verify(&mut game, cell, *at, *b);
        zone.lines.push(format!("读档后继续：{line}"));
    }
    yard.lines
        .extend(garden::verify(&mut game, &plots, "读档后：")?);
    ranch
        .lines
        .extend(fauna::verify(&mut game, &cows, "读档后：")?);
    range
        .lines
        .extend(fauna::verify(&mut game, &mobs, "读档后：")?);
    if let Some(p) = pump {
        field.lines.push(wells::verify(&mut game, p)?);
    }
    belt.lines.extend(lines::verify(&mut game, &belts)?);
    sorter.lines.extend(sorting::verify(&mut game)?);
    oven.lines.push(kiln::verify(&mut game)?);
    foundry.lines.push(smelting::verify(&mut game)?);
    disks.lines.push(vault::verify(&mut game)?);
    fluids
        .lines
        .extend(fluid_cells::verify(&mut game, "读档后："));
    bees.lines.extend(apiary::verify(&mut game, "读档后："));
    cabinets
        .lines
        .extend(drawers::verify(&mut game, "读档后：")?);
    burners.lines.extend(plants::verify(&mut game)?);
    atoms.lines.extend(reactors::verify(&mut game)?);
    // 这两个分区都要推进游戏时间，放前面会改变冶炼分区核对时的炉况。
    router.lines.extend(routing::verify(&mut game)?);
    locked.lines.extend(mw_showcase::locks::verify(&mut game)?);
    frequency
        .lines
        .push(mw_showcase::frequency::verify(&mut game)?);
    collector.lines.push(vacuum::verify(&mut game)?);
    // 终局分区也要推进游戏时间（一份微粒 300 秒），排在最后。
    particles
        .lines
        .extend(mw_showcase::endgame::verify(&mut game)?);
    spells.lines.extend(mw_showcase::magic::verify(&mut game)?);
    lap("verify");
    big.lines
        .extend(mega::sample(&mut game, &mods, 25, "读档后：")?);
    lap("sample");
    game.save()?;
    lap("save2");
    drop(game);
    let zones = [
        zone, fluids, bees, cabinets, yard, ranch, range, field, belt, sorter, router, bin, sink,
        locked, frequency, collector, oven, foundry, disks, burners, atoms, particles, spells, big,
    ];
    let pending: Vec<String> = cov
        .pending
        .iter()
        .map(|(i, w)| format!("{i}：{w}"))
        .collect();
    let text = report::render(&o.commit, &zones, &pending);
    std::fs::write(out.join("ZONES.md"), &text).map_err(|e| e.to_string())?;
    for l in zones.iter().flat_map(|z| &z.lines) {
        println!("{l}");
    }
    Ok(!zones.iter().any(|z| z.failed()))
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[test]
fn vacuum_zone_keeps_its_filter_and_contents_after_reopen() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-vacuum-zone-{}", std::process::id()));
    std::fs::create_dir(&world).map_err(|e| e.to_string())?;
    let run = || {
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        let mut report = vacuum::build(&mut game)?;
        game.save()?;
        drop(game);
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        report.lines.push(vacuum::verify(&mut game)?);
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(!report.failed(), "{:?}", report.lines);
    Ok(())
}

#[test]
fn drawers_zone_keeps_its_capacity_and_contents_after_reopen() -> Result<(), String> {
    let world = std::env::temp_dir().join(format!("mw-drawers-zone-{}", std::process::id()));
    std::fs::create_dir(&world).map_err(|e| e.to_string())?;
    let run = || {
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        let mut report = drawers::build(&mut game)?;
        game.save()?;
        drop(game);
        let mut game = open(&world, 1)?;
        ctx::hover(&mut game);
        report.lines.extend(drawers::verify(&mut game, "读档后：")?);
        Ok::<_, String>(report)
    };
    let report = run();
    std::fs::remove_dir_all(&world).map_err(|e| e.to_string())?;
    let report = report?;
    assert!(!report.failed(), "{:?}", report.lines);
    assert_eq!(report.lines.len(), 7, "{:?}", report.lines);
    Ok(())
}
