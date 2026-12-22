//! 混合工厂的布置：经生产宿主 [`FactoryState`] 放方块、灌料、加燃料，规则与单机、服务端同一份。
//!
//! 每排一条母线，西端一条主干把各排连成一张电网。排内按模块轮换：单机（发电机加一台机器）、
//! 物流线（原料箱经分叉管分给机器和备料箱，机器产物经管道进成品箱），以及间隔出现的电池。
use super::kinds::{kinds, registry, Y};
use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use std::collections::BTreeMap;

const PITCH: i32 = 4;
/// 每台机器灌的批数。
const BATCHES: u32 = 40;
/// 每隔多少个模块放一块电池。
const BATTERY_EVERY: usize = 16;

/// 布置好的场景。
pub struct Site {
    /// 推进时走游戏宿主的逐事件路径（没有分项）。
    pub game: bool,
    pub generators: usize,
    pub world: World,
    pub state: FactoryState,
    pub chests: Containers,
    pub machines: Vec<BlockPos>,
    /// 实际用到的机器种类与配方数。
    pub kinds: usize,
    pub recipes: usize,
    pub lines: usize,
    pub batteries: usize,
    /// 物流线的成品箱，用来确认货确实走通了。
    pub outputs: Vec<BlockPos>,
}

enum Module {
    Single(usize),
    Line(usize),
    Battery,
}

impl Module {
    fn width(&self) -> i32 {
        match self {
            Module::Single(_) => 3,
            Module::Line(_) => 9,
            Module::Battery => 1,
        }
    }
}

impl Site {
    /// 布置 `n` 台机器。`storage` 为假时不放电池。
    #[allow(dead_code)] // 各示例共用本模块，只有曲线示例用它。
    pub fn build(n: usize, storage: bool) -> Result<Self, String> {
        Self::build_powered(n, storage, false)
    }

    /// 同 [`Self::build`]；`short` 时只给一半发电机加燃料。
    pub fn build_powered(n: usize, storage: bool, short: bool) -> Result<Self, String> {
        let reg = registry()?;
        let (items, book) = mw_content::default_items().map_err(|e| format!("{e:?}"))?;
        let (state, _) = FactoryState::open(&reg, items, &book, 1, None)?;
        let kinds = kinds(&reg)?;
        // 物流线的原料从一个箱子来，只用单一原料的配方。
        let line_kinds: Vec<usize> = (0..kinds.len())
            .filter(|&k| kinds[k].recipes.iter().any(|r| r.len() == 1))
            .collect();
        if line_kinds.is_empty() {
            return Err("没有可用的机器配方".into());
        }

        let mut modules = Vec::new();
        let (mut count, mut i) = (0, 0usize);
        while count < n {
            if storage && i % BATTERY_EVERY == BATTERY_EVERY - 1 {
                modules.push(Module::Battery);
            } else if i % 4 == 0 {
                modules.push(Module::Line(line_kinds[(i / 4) % line_kinds.len()]));
                count += 1;
            } else {
                modules.push(Module::Single(i % kinds.len()));
                count += 1;
            }
            i += 1;
        }
        // 排长与展示世界的万台区同量级；过长的排会让电网树超过按分支求解的深度上限。
        let row_len = ((n as f64).sqrt() as i32 * 4).clamp(64, 384);
        // 先排版，才知道要多少区块。
        let mut placed = Vec::with_capacity(modules.len());
        let (mut x, mut z) = (0, 1);
        for m in modules {
            if x + m.width() > row_len {
                (x, z) = (0, z + PITCH);
            }
            let w = m.width();
            placed.push((m, x, z));
            x += w + 1;
        }
        let last_z = z;

        let mut world = World::new();
        for cx in -1..=(row_len / 16 + 1) {
            for cz in -1..=(last_z / 16 + 1) {
                world.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let block = |name: &str| {
            reg.lookup(&format!("base:{name}"))
                .ok_or(format!("缺少方块 {name}"))
        };
        let (generator, cable, pipe, chest, battery) = (
            block("generator")?,
            block("cable")?,
            block("pipe_t0")?,
            block("chest")?,
            block("battery")?,
        );
        let fork = block("pipe_fork")?;
        let at = |x: i32, z: i32| BlockPos::new(x, Y, z);
        for bz in (1..=last_z).step_by(PITCH as usize) {
            for x in -1..row_len {
                world.set_block(at(x, bz + 1), cable);
            }
        }
        for tz in 2..=last_z + 1 {
            world.set_block(at(-1, tz), cable);
        }
        let mut generators = Vec::new();
        let mut machines = Vec::new();
        let mut stock = Vec::new();
        let mut feed = Vec::new();
        let mut arrows = Vec::new();
        let (mut lines, mut batteries, mut seen) = (0, 0, BTreeMap::new());
        let mut outputs = Vec::new();
        for (i, (m, x, z)) in placed.iter().enumerate() {
            let (x, z) = (*x, *z);
            match *m {
                Module::Battery => {
                    world.set_block(at(x, z), battery);
                    batteries += 1;
                }
                Module::Single(k) => {
                    let id = block(&kinds[k].station)?;
                    world.set_block(at(x, z), generator);
                    world.set_block(at(x + 2, z), id);
                    generators.push(at(x, z));
                    machines.push(at(x + 2, z));
                    let r = (i / kinds.len()) % kinds[k].recipes.len();
                    stock.push((at(x + 2, z), k, r));
                    seen.insert((k, r), ());
                }
                Module::Line(k) => {
                    let id = block(&kinds[k].station)?;
                    // 分叉口要有三个管道邻格（来向加两路），紧贴箱子的那一段不能省。
                    for (dx, dz, b) in [
                        (0, 0, chest),
                        (1, 0, pipe),
                        (2, 0, fork),
                        (3, 0, pipe),
                        (4, 0, id),
                        (5, 0, pipe),
                        (6, 0, chest),
                        (8, 0, generator),
                        (2, -1, pipe),
                        (2, -2, chest),
                    ] {
                        world.set_block(at(x + dx, z + dz), b);
                    }
                    generators.push(at(x + 8, z));
                    machines.push(at(x + 4, z));
                    let single: Vec<usize> = (0..kinds[k].recipes.len())
                        .filter(|&r| kinds[k].recipes[r].len() == 1)
                        .collect();
                    let r = single[(i / kinds.len()) % single.len()];
                    feed.push((at(x, z), k, r));
                    seen.insert((k, r), ());
                    arrows.push((at(x + 5, z), at(x + 6, z)));
                    outputs.push(at(x + 6, z));
                    lines += 1;
                }
            }
        }

        let mut chests = Containers::new(&reg, 64);
        let mut state = state;
        let events = world.drain_events();
        let mut lost = chests.on_events(&world, &events);
        lost.extend(state.on_events(&world, &events, &mut chests));
        for (from, to) in arrows {
            if !state.conduits.set_arrow(&world, from, to) {
                return Err(format!("箭头设置失败 {from:?}"));
            }
        }
        lost.extend(state.on_events(&world, &[], &mut chests));
        if !lost.is_empty() {
            return Err(format!("布置时掉落了 {} 项", lost.len()));
        }
        let generator_count = generators.len();
        for (i, g) in generators.into_iter().enumerate() {
            if short && i % 2 == 1 {
                continue;
            }
            for _ in 0..16 {
                if state.industry.add_fuel(g, "coal", 64) == 0 {
                    break;
                }
            }
        }
        let item = |state: &FactoryState, key: &str| {
            let id = state.industry.items().id(key);
            id.map(|i| i.0).ok_or(format!("缺少物品 {key}"))
        };
        for (pos, k, r) in stock {
            for (key, count) in &kinds[k].recipes[r] {
                let id = item(&state, key)?;
                state
                    .industry
                    .with_machine(pos, |m| m.input.insert(id, count * BATCHES))
                    .ok_or("机器没有登记")?;
            }
        }
        for (pos, k, r) in feed {
            let (key, count) = &kinds[k].recipes[r][0];
            let id = item(&state, key)?;
            let source = chests.chest_at(&world, pos).ok_or("箱子没有登记")?;
            let given = source.write().unwrap().give(Stack {
                item: id,
                count: count * BATCHES,
            });
            if given == 0 {
                return Err(format!("箱子放不下 {key}"));
            }
        }
        Ok(Self {
            game: false,
            world,
            state,
            chests,
            machines,
            kinds: kinds.len(),
            recipes: seen.len(),
            lines,
            batteries,
            generators: generator_count,
            outputs,
        })
    }
}
