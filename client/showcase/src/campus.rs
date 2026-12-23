//! 样板厂区：把 `data/campus/` 里的造型数据搭成可直接载入的存档。
//!
//! 数据由 `tools/gen_campus_*.py` 生成。`view` 行是机位（名称、眼睛坐标、偏航、俯仰、时刻），
//! `= 方块名` 之后每行是一个长方体的两角 `x y z x y z`；y=0 是地面那一层。
//! `+ 名称 x y z` 最后才放：名称是载具图纸就摆一辆整车，否则是一台机器的主格，它自己占好其余格子。
//! 汽车厂区、造船厂区、港口、净水和光伏厂区还带供料和管道流向，搭好后自己开工，见 [`Flow`]。
//! [`running_hall`] 里的样板厂房例外：它们通了电、正在运转，不是纯造型。
//! 存档目录里另放一份 `campus-views.txt`，截图工具按它取景。

use crate::campus_run::Flow;
use crate::{ctx, running_hall};
use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// 区块边长。
const SIZE: i32 = 16;
/// 存档里放机位的文件名。
pub const VIEWS_FILE: &str = "campus-views.txt";
/// 全部样板厂区：标识与造型数据。
const ALL: [(&str, &str); 9] = [
    ("silicon", include_str!("../data/campus/silicon.txt")),
    ("steel", include_str!("../data/campus/steel.txt")),
    ("refinery", include_str!("../data/campus/refinery.txt")),
    ("battery", include_str!("../data/campus/battery.txt")),
    ("car", include_str!("../data/campus/car.txt")),
    ("ship", include_str!("../data/campus/ship.txt")),
    ("port", include_str!("../data/campus/port.txt")),
    ("water", include_str!("../data/campus/water.txt")),
    ("solar", include_str!("../data/campus/solar.txt")),
];

/// 一座厂区的造型：按区块归好的方块，和机位原文。
pub(crate) struct Plan<'a> {
    chunks: BTreeMap<[i32; 3], Vec<(BlockPos, &'a str)>>,
    /// 最后才放的机器和整车。
    late: Vec<(BlockPos, &'a str)>,
    pub(crate) views: Vec<&'a str>,
    flow: Flow<'a>,
}

pub(crate) fn parse(text: &str) -> Result<Plan<'_>, String> {
    let mut plan = Plan {
        chunks: BTreeMap::new(),
        late: Vec::new(),
        views: Vec::new(),
        flow: Flow::default(),
    };
    let ground = FLAT_SURFACE as i32;
    let mut name = "";
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        if let Some(view) = line.strip_prefix("view ") {
            plan.views.push(view);
            continue;
        }
        if let Some(stand) = line.strip_prefix("+ ") {
            let (what, at) = stand.split_once(' ').unwrap_or((stand, ""));
            let n: Vec<i32> = at.split(' ').filter_map(|v| v.parse().ok()).collect();
            let [x, y, z] = n[..] else {
                return Err(format!("看不懂的一行：{line}"));
            };
            let at = BlockPos::new(x, y + ground, z);
            if mw_vehicle_plan::plan(what).is_none() {
                plan.flow.machines.push(at);
            }
            plan.late.push((at, what));
            continue;
        }
        if plan.flow.take(line)? {
            continue;
        }
        if let Some(block) = line.strip_prefix("= ") {
            name = block;
            continue;
        }
        let n: Vec<i32> = line.split(' ').filter_map(|v| v.parse().ok()).collect();
        let [x0, y0, z0, x1, y1, z1] = n[..] else {
            return Err(format!("看不懂的一行：{line}"));
        };
        if name.starts_with("plant_terminal") {
            plan.flow.terminals.push(BlockPos::new(x0, y0 + ground, z0));
        }
        for x in x0..=x1 {
            for y in y0 + ground..=y1 + ground {
                for z in z0..=z1 {
                    let at = [x, y, z].map(|v| v.div_euclid(SIZE));
                    let cells = plan.chunks.entry([at[0], at[2], at[1]]).or_default();
                    cells.push((BlockPos::new(x, y, z), name));
                }
            }
        }
    }
    Ok(plan)
}

/// 用到的每种方块的编号；缺了就一次报全。
fn lookup<'a>(game: &VoxelGame, plan: &Plan<'a>) -> Result<BTreeMap<&'a str, BlockId>, String> {
    let mut ids = BTreeMap::from([("air", AIR)]);
    let mut missing = BTreeSet::new();
    for name in plan.chunks.values().flatten().map(|c| c.1) {
        if ids.contains_key(name) || missing.contains(name) {
            continue;
        }
        match game.registry().lookup(&format!("base:{name}")) {
            Some(id) => drop(ids.insert(name, id)),
            None => drop(missing.insert(name)),
        }
    }
    if missing.is_empty() {
        return Ok(ids);
    }
    Err(format!("没有这些方块：{missing:?}"))
}

pub(crate) fn place(game: &mut VoxelGame, plan: &Plan<'_>) -> Result<usize, String> {
    let ids = lookup(game, plan)?;
    let mut count = 0;
    for ([cx, cz, cy], cells) in &plan.chunks {
        let middle = [*cx, *cy, *cz].map(|c| c * SIZE + SIZE / 2);
        ctx::goto(game, BlockPos::new(middle[0], middle[1], middle[2]))?;
        for (at, name) in cells {
            ctx::put(game, *at, ids[name])?;
            count += 1;
        }
    }
    for &(at, what) in &plan.late {
        count += stand(game, at, what)?;
    }
    Ok(count)
}

/// 摆一台机器或一辆整车，返回放下的方块数。
fn stand(game: &mut VoxelGame, at: BlockPos, what: &str) -> Result<usize, String> {
    ctx::goto(game, at)?;
    let cells = match mw_vehicle_plan::plan(what) {
        Some(car) => car.cells().collect(),
        None => vec![([0; 3], what)],
    };
    for &(cell, name) in &cells {
        let id = game
            .registry()
            .lookup(&format!("base:{}", name.trim_start_matches("base:")));
        let id = id.ok_or_else(|| format!("没有方块 {name}"))?;
        ctx::put(game, at.offset(cell), id)?;
    }
    ctx::settle(game, 2);
    Ok(cells.len())
}

/// 在 `dir` 开一局超平坦的新世界，玩家悬空。
pub(crate) fn open(dir: &Path) -> Result<VoxelGame, String> {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.to_path_buf()),
        1,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )?;
    ctx::hover(&mut game);
    Ok(game)
}

fn build(text: &str, dir: &Path) -> Result<usize, String> {
    let mut game = open(dir)?;
    let plan = parse(text)?;
    let count = place(&mut game, &plan)?;
    if let Some(n) = plan.flow.start(&mut game)? {
        println!("ok 厂区开工，产出 {n} 件（港口是箱）");
    }
    if let Some(view) = plan.views.first() {
        let n: Vec<f32> = view.split(' ').filter_map(|v| v.parse().ok()).collect();
        if let [x, y, z, ..] = n[..] {
            game.teleport(glam::Vec3::new(x, y + FLAT_SURFACE as f32, z));
        }
    }
    game.set_time_hours(16.5);
    game.save()?;
    std::fs::write(dir.join(VIEWS_FILE), plan.views.join("\n")).map_err(|e| e.to_string())?;
    Ok(count)
}

/// 在开着的世界里搭好一座样板厂区，带生产的顺便开工。返回产出多少件成品，只是造型的返回 `None`。
pub fn raise(game: &mut VoxelGame, slug: &str) -> Result<Option<u32>, String> {
    let found = ALL.iter().find(|c| c.0 == slug);
    let (_, text) = found.ok_or_else(|| format!("没有厂区 {slug}"))?;
    let plan = parse(text)?;
    place(game, &plan)?;
    plan.flow.start(game)
}

/// 正在运转的一座样板厂房。
fn build_running(sample: &running_hall::Sample, dir: &Path) -> Result<(), String> {
    let mut game = open(dir)?;
    let report = sample.build(&mut game)?;
    if report.failed() {
        return Err(report.lines.join("；"));
    }
    game.save()?;
    std::fs::write(dir.join(VIEWS_FILE), sample.views).map_err(|e| e.to_string())
}

/// 正在运转的核电站厂区。占地大、生成慢，不含在 `all` 里。
fn build_nuclear(dir: &Path) -> Result<(), String> {
    let mut game = open(dir)?;
    let report = crate::nuclear::build(&mut game)?;
    if report.failed() {
        return Err(report.lines.join("；"));
    }
    game.save()
}

/// 在 `out` 下为每座选中的厂区各建一个存档目录；`which` 是标识或 `all`。
pub fn build_named(which: &str, out: &Path) -> Result<(), String> {
    if let Some(sample) = running_hall::ALL.iter().find(|s| s.id == which) {
        return build_running(sample, &out.join(which));
    }
    if which == "nuclear" {
        return build_nuclear(&out.join(which));
    }
    let picked = ALL.iter().filter(|c| which == "all" || c.0 == which);
    let mut any = false;
    for (slug, text) in picked {
        any = true;
        let dir = out.join(slug);
        if dir.exists() {
            return Err(format!("{} 已存在，请换个目录", dir.display()));
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        println!("ok 厂区 {}：{} 格", dir.display(), build(text, &dir)?);
    }
    if any {
        return Ok(());
    }
    let running = running_hall::ALL.map(|s| s.id);
    let names = [&ALL.map(|c| c.0)[..], &running, &["nuclear"]]
        .concat()
        .join("、");
    Err(format!("没有厂区 {which}，可选：all、{names}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 每座厂区的方块都登记过，重新打开后第一个机位没被挡住，地面也在。
    #[test]
    fn every_campus_builds_and_reopens() {
        let root = std::env::temp_dir().join(format!("mw-campus-{}", std::process::id()));
        build_named("all", &root).unwrap();
        for (slug, text) in ALL {
            let view = parse(text).unwrap().views[0].to_owned();
            let n: Vec<f32> = view.split(' ').filter_map(|v| v.parse().ok()).collect();
            let ground = FLAT_SURFACE as i32;
            let eye = BlockPos::new(n[0] as i32, n[1] as i32 + ground, n[2] as i32);
            let cfg = StreamConfig {
                radius_h: 2,
                radius_v: 2,
                threads: 2,
                ..StreamConfig::default()
            };
            let dir = root.join(slug);
            assert!(dir.join(VIEWS_FILE).is_file());
            let mut game = VoxelGame::open_with(&Models::default(), Some(dir), 1, cfg).unwrap();
            ctx::hover(&mut game);
            ctx::goto(&mut game, eye).unwrap();
            assert_eq!(game.block(eye), Some(AIR), "{slug}");
        }
        assert!(build_named("nowhere", &root).is_err());
        assert!(build_named("all", &root).is_err(), "不能盖掉已有存档");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
