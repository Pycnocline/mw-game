//! 万台规模的运转工厂：把配方表派生出的单元和物品管线成片铺开，
//! 每个模块自带发电机、线缆并灌好料，随世界一起保存。
//!
//! 模块样式取自 [`factory::machines`] 与 [`lines::derive`]，设备清单不写死；
//! 目标设备数由 `--mega N` 指定，默认见 [`DEFAULT_TARGET`]。

use crate::ctx::{goto, put, revive, settle, wait_loaded};
use crate::factory::{machines, Cell, COAL_STEP};
use crate::lines::{derive, Line};
use crate::mega_grid::{lay, Tally};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 每一站推进的游戏毫秒数。
pub const WARM_MS: u64 = 20_000;
/// 默认目标设备数。
pub const DEFAULT_TARGET: usize = 10_000;
/// 工厂区西端。
pub const ORIGIN_X: i32 = 640;
const Y: i32 = 65;
/// 行间距（行间留出母线和空隙）。
const ROW_PITCH: i32 = 3;
/// 一行最长多少格。
const ROW_LEN: i32 = 384;
/// 预热时的批数。设备在预热期间一直在跑，灌多了每一站都要为全部在跑的设备付算力，
/// 总耗时随规模平方增长；所以预热少灌，结束后再补到 [`BATCHES`]。
const WARM_BATCHES: u32 = 5;
/// 预热完成后补到的批数，足够跑很久。
const BATCHES: u32 = 400;
const PIPES: i32 = 2;
const BUS_CABLE: &str = "cable";

/// 一个已搭好的模块，抽样核对用。
#[derive(Clone, Debug)]
pub struct Module {
    /// 模块里产出端设备的位置。
    pub at: BlockPos,
    /// 要看的产物物品键。
    pub product: String,
    /// 模块包含的设备数。
    pub machines: usize,
    /// 要补料的设备与它的配料。
    pub stock: Vec<(BlockPos, Vec<(String, u32)>)>,
}

/// 刚铺下的模块与它的发电机位置，等放置事件被吸收后再点火、灌料。
type Placed = (Module, Vec<BlockPos>);

/// 吸收放置事件，再给这批模块的发电机加煤、给设备灌料。吸收一次要重算整张电网，
/// 成本随已铺设备数增长，所以按“站”批量做，不逐模块做。
fn commit(game: &mut VoxelGame, batch: &mut Vec<Placed>) {
    if batch.is_empty() {
        return;
    }
    settle(game, 1);
    for (m, gens) in batch.drain(..) {
        gens.into_iter().for_each(|g| fuel(game, g));
        for (at, inputs) in &m.stock {
            seed(game, *at, inputs);
        }
    }
}

struct Blocks {
    generator: BlockId,
    cable: BlockId,
    pipe: BlockId,
}

fn named(game: &VoxelGame, n: &str) -> Result<BlockId, String> {
    game.registry()
        .lookup(&format!("base:{n}"))
        .ok_or(format!("缺少方块 {n}"))
}

fn fuel(game: &mut VoxelGame, gen: BlockPos) {
    if let Some(ind) = game.industry() {
        for _ in 0..16 {
            if ind.add_fuel(gen, "coal", COAL_STEP) == 0 {
                break;
            }
        }
    }
}

fn seed(game: &mut VoxelGame, at: BlockPos, inputs: &[(String, u32)]) {
    let Some(ind) = game.industry() else { return };
    for (key, n) in inputs {
        if let Some(item) = ind.items().id(key) {
            let amount = n * WARM_BATCHES;
            ind.with_machine(at, |unit| unit.input.insert(item.0, amount));
        }
    }
}

fn single(
    game: &mut VoxelGame,
    b: &Blocks,
    cell: &Cell,
    x: i32,
    z: i32,
) -> Result<Option<Placed>, String> {
    let Some(machine) = game.registry().lookup(&format!("base:{}", cell.station)) else {
        return Ok(None);
    };
    let p = |d: i32| BlockPos::new(x + d, Y, z);
    put(game, p(0), b.generator)?;
    put(game, p(2), machine)?;
    let Some(line) = cell.recipes.first() else {
        return Ok(None);
    };
    let at = p(2);
    let stock = vec![(at, line.inputs.clone())];
    let module = Module {
        at,
        product: line.product.clone(),
        machines: 1,
        stock,
    };
    Ok(Some((module, vec![p(0)])))
}

fn linked(game: &mut VoxelGame, b: &Blocks, l: &Line, x: i32, z: i32) -> Result<Placed, String> {
    let p = |d: i32| BlockPos::new(x + d, Y, z);
    let (up, down) = (named(game, &l.from)?, named(game, &l.to)?);
    put(game, p(0), b.generator)?;
    put(game, p(2), up)?;
    for i in 0..PIPES {
        put(game, p(3 + i), b.pipe)?;
    }
    put(game, p(3 + PIPES), down)?;
    put(game, p(5 + PIPES), b.generator)?;
    let stock = vec![
        (p(2), l.up_inputs.clone()),
        (p(3 + PIPES), l.down_inputs.clone()),
    ];
    let module = Module {
        at: p(3 + PIPES),
        product: l.product.clone(),
        machines: 2,
        stock,
    };
    Ok((module, vec![p(0), p(5 + PIPES)]))
}

/// 大步推进游戏时间。工业只依赖游戏时间，步长不影响结果，
/// 而每帧的固定开销与设备数成正比，所以用最少的帧数。
fn leap(game: &mut VoxelGame, ms: u64) {
    let target = game.base_snapshot().now_ms + ms;
    while game.base_snapshot().now_ms < target {
        let left = target - game.base_snapshot().now_ms;
        game.frame(&FrameInput::default(), (left.min(10_000) as f32) / 1000.);
    }
}

/// 沿一行每隔 32 格站一站并推进游戏时间。管线只在已加载区块里搬运，
/// 所以要人到场才能让这一行的物流真正跑起来，产出随存档保留。
fn warm(game: &mut VoxelGame, z: i32, ms: u64) -> Result<(), String> {
    let mut x = ORIGIN_X;
    while x < ORIGIN_X + ROW_LEN {
        goto(game, BlockPos::new(x, Y, z))?;
        leap(game, ms);
        x += 32;
    }
    Ok(())
}

/// 铺满 `target` 台设备，返回报告与全部模块。
pub fn build(
    game: &mut VoxelGame,
    target: usize,
    warm_ms: u64,
) -> Result<(ZoneReport, Vec<Module>), String> {
    let b = Blocks {
        generator: named(game, "generator")?,
        cable: named(game, BUS_CABLE)?,
        pipe: named(game, "pipe_t0")?,
    };
    let cells = machines(game);
    let lines = derive(game);
    let mut mods: Vec<Module> = Vec::new();
    let (mut x, mut z, mut tally, mut i) = (ORIGIN_X, 0, Tally::default(), 0usize);
    let mut stood = i32::MIN;
    let mut batch: Vec<Placed> = Vec::new();
    while tally.machines < target {
        let width = if i % 3 == 0 && !lines.is_empty() {
            8
        } else {
            4
        };
        if x + width > ORIGIN_X + ROW_LEN {
            commit(game, &mut batch);
            warm(game, z, warm_ms)?;
            x = ORIGIN_X;
            z += ROW_PITCH;
            stood = i32::MIN;
        }
        revive(game);
        // 人跟着铺设位置走，保证写入的区块已加载。
        if stood == i32::MIN || x - stood >= 24 {
            commit(game, &mut batch);
            goto(game, BlockPos::new(x + 8, Y, z))?;
            stood = x;
        }
        wait_loaded(game, BlockPos::new(x + width, Y, z))?;
        tally.cables += lay(game, b.cable, (x, width, z), (ORIGIN_X, Y, ROW_PITCH))?;
        let m = if i % 3 == 0 && !lines.is_empty() {
            Some(linked(game, &b, &lines[(i / 3) % lines.len()], x, z)?)
        } else if cells.is_empty() {
            None
        } else {
            single(game, &b, &cells[i % cells.len()], x, z)?
        };
        if let Some(placed) = m {
            tally.machines += placed.0.machines;
            tally.generators += placed.1.len();
            // 两台连成的产线之间才有物品管。
            tally.pipes += (placed.0.machines - 1) * PIPES as usize;
            mods.push(placed.0.clone());
            batch.push(placed);
        }
        x += width + 1;
        i += 1;
    }
    commit(game, &mut batch);
    warm(game, z, warm_ms)?;
    let report = ZoneReport {
        id: "mega".into(),
        center: [ORIGIN_X + ROW_LEN / 2, Y, z / 2],
        title: format!("规模化工厂：{tally}，{} 个模块", mods.len()),
        lines: Vec::new(),
    };
    Ok((report, mods))
}

/// 产出端设备当前输出里的产物数。
pub fn produced(game: &mut VoxelGame, m: &Module) -> u32 {
    game.industry()
        .and_then(|ind| {
            let id = ind.items().id(&m.product)?;
            ind.read_machine(m.at, |mach| mach.output.count(id.0))
        })
        .unwrap_or(0)
}

/// 每 `stride` 个模块抽一个，去现场确认有产出。
pub fn sample(
    game: &mut VoxelGame,
    mods: &[Module],
    stride: usize,
    label: &str,
) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut seen = 0;
    let mut bad = 0;
    for m in mods.iter().step_by(stride.max(1)) {
        goto(game, m.at)?;
        settle(game, 2);
        let n = produced(game, m);
        seen += 1;
        if n == 0 {
            bad += 1;
            out.push(format!(
                "FAIL {label}@{},{},{} 没有产出 {}",
                m.at.x, m.at.y, m.at.z, m.product
            ));
        }
    }
    if bad == 0 {
        out.push(format!("ok {label}抽样 {seen} 个模块，均有产出"));
    }
    Ok(out)
}

/// 不去现场，直接数有多少模块已有产出；任何一个没有都记 `FAIL`。
pub fn census_line(game: &mut VoxelGame, mods: &[Module]) -> String {
    let live = mods.iter().filter(|m| produced(game, m) > 0).count();
    if live == mods.len() {
        format!("ok 推进后全部 {live} 个模块都有产出")
    } else {
        format!("FAIL 推进后只有 {live}/{} 个模块有产出", mods.len())
    }
}

/// 预热结束后把原料补到 [`BATCHES`] 批，世界一加载设备就能长时间运转。
pub fn top_up(game: &mut VoxelGame, mods: &[Module]) {
    let Some(ind) = game.industry() else { return };
    for m in mods {
        for (at, inputs) in &m.stock {
            for (key, n) in inputs {
                if let Some(item) = ind.items().id(key) {
                    let more = n * (BATCHES - WARM_BATCHES);
                    ind.with_machine(*at, |mach| mach.input.insert(item.0, more));
                }
            }
        }
    }
}
