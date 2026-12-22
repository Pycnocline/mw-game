//! `mw-showcase`：生成展示测试世界。
//! ```text
//! mw-showcase --out DIR [--seed N] [--run-ms MS] [--commit TEXT] [--mega N]
//! mw-showcase --check-coverage
//! mw-showcase --out DIR --vista all|标识
//! ```
//! `--vista` 只生成光影验收景观，每处一个存档 `DIR/<标识>/`；`campus-all`、`campus-<标识>` 生成样板厂区。其余生成结果：`DIR/world/` 是可直接拖进游戏 `worlds/` 目录的存档，`DIR/ZONES.md` 是分区说明。
//! 任一单元验证失败或有未覆盖的玩法包时以非零状态退出。

mod opts;

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_showcase::{
    apiary, coverage, ctx, disposal, drawer_hub, drawers, factory, farm, fauna, fluid_cells,
    garden, kiln, lines, mega, nuclear, plants, reactors, report, routing, running_hall, smelting,
    sorting, vacuum, vault, wells,
};
use mw_stream::StreamConfig;
use mw_worldgen::FLAT_PRESET;
use opts::{parse, USAGE};
use std::process::ExitCode;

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
    if let Some(which) = &o.vista {
        return mw_showcase::vista::build_named(which, o.out.as_deref().ok_or(USAGE)?)
            .map(|_| true);
    }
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
    // 覆盖缺口不挡生成：世界照常产出，最后仍以非零状态退出。
    if o.check_only {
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
    let mut crops = farm::build(&mut game)?;
    let mut cabinets = drawers::build(&mut game)?;
    let mut cabinet_hub = drawer_hub::build(&mut game)?;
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
    let mut station = nuclear::build(&mut game)?;
    let mut halls = running_hall::build_all(&mut game)?;
    let mut particles = mw_showcase::endgame::build(&mut game)?;
    let mut tower = mw_showcase::tower::build(&mut game)?;
    let mut resolver = mw_showcase::resolver::build(&mut game)?;
    let mut spells = mw_showcase::magic::build(&mut game)?;
    let mut genes = mw_showcase::lab::build(&mut game)?;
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
    crops.lines.extend(farm::verify(&mut game, "读档后："));
    cabinets
        .lines
        .extend(drawers::verify(&mut game, "读档后：")?);
    cabinet_hub
        .lines
        .extend(drawer_hub::verify(&mut game, "读档后：")?);
    burners.lines.extend(plants::verify(&mut game)?);
    atoms.lines.extend(reactors::verify(&mut game)?);
    station.lines.extend(nuclear::verify(&mut game)?);
    running_hall::verify_all(&mut game, &mut halls)?;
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
    genes
        .lines
        .extend(mw_showcase::lab::verify(&mut game, "读档后："));
    tower.lines.extend(mw_showcase::tower::verify(&mut game)?);
    resolver
        .lines
        .extend(mw_showcase::resolver::verify(&mut game)?);
    lap("verify");
    big.lines
        .extend(mega::sample(&mut game, &mods, 25, "读档后：")?);
    lap("sample");
    game.save()?;
    lap("save2");
    drop(game);
    let mut zones = vec![
        zone,
        fluids,
        bees,
        crops,
        cabinets,
        cabinet_hub,
        yard,
        ranch,
        range,
        field,
        belt,
        sorter,
        router,
        bin,
        sink,
        locked,
        frequency,
        collector,
        oven,
        foundry,
        disks,
        burners,
        atoms,
        station,
        particles,
        tower,
        resolver,
        spells,
        genes,
        big,
    ];
    zones.extend(halls);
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
    Ok(cov.ok() && !zones.iter().any(|z| z.failed()))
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

#[cfg(test)]
mod zone_tests;
