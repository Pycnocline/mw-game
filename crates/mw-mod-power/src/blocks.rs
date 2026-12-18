//! 方块电网的无窗口宿主。设备位置和燃料按稳定名称持久化，复用桌面现场的布线入口。
use crate::site;
use mw_content::Content;
use mw_items::{builtin, ItemRegistry};
use mw_machine::{Factory, Plant};
use mw_power::{GreedyAllocator, Grid, GridSpec};
use mw_runtime::{BuildError, Builder, Context, Module, Reader, System, Wake, Writer};
use mw_world::{register_machine_blocks, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::collections::BTreeMap;

/// 方块电网与固定负载基准电网使用独立的存档域。
pub const BLOCK_POWER_ID: &str = "base:block_power";
const BLOCKS: [&str; 5] = [
    "base:wire",
    "base:cable",
    "base:generator",
    "base:solar_panel_t1",
    "base:battery",
];

/// 登记方块电网，支持 place x y z 方块名、fuel x y z 物品名 数量、remove x y z。
pub struct BlockPowerModule;

impl Module for BlockPowerModule {
    fn id(&self) -> &'static str {
        BLOCK_POWER_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.registry().kind("block");
        b.registry().ids("block", BLOCKS.map(String::from))?;
        b.system(Blocks::new().map_err(BuildError::Invalid)?)
    }
}

/// 方块与当前电量的只读快照。
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct PowerReading {
    /// 设备和线缆的稳定名称。
    pub blocks: BTreeMap<BlockPos, String>,
    /// 发电机剩余燃料和电池存量，单位为毫能量。
    pub energy: BTreeMap<BlockPos, u64>,
}

/// 能量结算完成通知。消费端按需获取电力读数。
pub struct PowerChanged;

/// 由宿主在联合结算时临时借用的电力设备集合。
pub struct Blocks {
    world: World,
    reg: Registry,
    items: ItemRegistry,
    blocks: BTreeMap<BlockPos, String>,
    // 同优先级的电池按接入先后分配，坐标表不能代替接入顺序。
    installed: Vec<BlockPos>,
    factory: Factory,
    wiring: Option<(Vec<BlockPos>, BTreeMap<BlockPos, usize>)>,
}

fn check(pos: BlockPos) -> Result<(), String> {
    if [pos.x, pos.y, pos.z]
        .iter()
        .any(|i| i.unsigned_abs() > 30_000_000)
    {
        return Err("电力设备坐标越界".into());
    }
    Ok(())
}

impl Blocks {
    fn new() -> Result<Self, String> {
        let mut reg = Registry::new();
        register_machine_blocks(&mut reg)?;
        let (items, recipes) = builtin().map_err(|e| format!("{e:?}"))?;
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(GreedyAllocator),
        ));
        Content::load(&items, &recipes, &reg)
            .map_err(|e| e.0)?
            .install(&mut factory);
        Ok(Self {
            world: World::new(),
            reg,
            items,
            blocks: BTreeMap::new(),
            installed: Vec::new(),
            factory,
            wiring: None,
        })
    }

    fn edit(&mut self, now: u64, p: BlockPos, name: Option<&str>) -> Result<(), String> {
        check(p)?;
        let id = if let Some(key) = name {
            if !BLOCKS.contains(&key) || self.blocks.contains_key(&p) {
                return Err("未知电力方块或位置已占用".into());
            }
            let id = self.reg.lookup(key).ok_or("未登记的方块")?;
            self.factory.tick_to(now)?;
            if !self.world.is_loaded(p.chunk()) {
                self.world.insert_chunk(p.chunk(), Chunk::default());
                self.world.drain_events();
            }
            self.blocks.insert(p, key.into());
            self.installed.push(p);
            id
        } else {
            if !self.blocks.contains_key(&p) {
                return Err("位置无电力方块".into());
            }
            self.factory.tick_to(now)?;
            self.blocks.remove(&p);
            self.installed.retain(|pos| *pos != p);
            AIR
        };
        self.wiring = None;
        self.world.set_block(p, id);
        let events = self.world.drain_events();
        site::apply(&mut self.factory, &self.world, &events);
        if name.is_none() && !self.blocks.keys().any(|k| k.chunk() == p.chunk()) {
            self.world.remove_chunk(p.chunk());
            self.world.drain_events();
        }
        Ok(())
    }

    /// 由宿主在同一提交边界内临时接入外部负载。拓扑变化时才重建网络。
    pub fn settle(
        &mut self,
        now: u64,
        terminals: Vec<BlockPos>,
        apply: impl FnOnce(&BTreeMap<BlockPos, usize>, &mut Factory),
    ) -> bool {
        if self
            .wiring
            .as_ref()
            .is_none_or(|(old, _)| old != &terminals)
        {
            let mut all = self.factory.power.positions();
            all.extend_from_slice(&terminals);
            let mut net = self.factory.cables.network(&all);
            let grid = self.factory.plant.grid_mut();
            // 旧版独立域可在同一坐标放设备。保留旧物品，重叠负载停机到玩家移走一方。
            let occupied = terminals
                .iter()
                .filter(|p| self.blocks.contains_key(p))
                .copied()
                .collect::<Vec<_>>();
            grid.set_network(net.nodes + occupied.len(), net.links.clone());
            self.factory.power.rewire(grid, &net);
            for (i, p) in occupied.into_iter().enumerate() {
                net.attach.insert(p, net.nodes + i);
            }
            self.wiring = Some((terminals, net.attach));
        }
        let before = self.levels();
        apply(&self.wiring.as_ref().unwrap().1, &mut self.factory);
        debug_assert_eq!(self.factory.plant.now_ms(), now);
        before != self.levels()
    }

    fn levels(&self) -> BTreeMap<BlockPos, u64> {
        self.factory
            .power
            .energy_levels(self.factory.plant.grid())
            .into_iter()
            .collect()
    }

    fn next(&self, now: u64) -> Wake {
        if self.factory.power.has_sun() {
            if let Some(t) = now.checked_add(1000 - now % 1000) {
                return Wake::At(t);
            }
        }
        Wake::Idle
    }
}

impl System for Blocks {
    type Snapshot = PowerReading;
    fn name(&self) -> &'static str {
        BLOCK_POWER_ID
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, now: u64) -> Option<Wake> {
        Some(self.next(now))
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let before = self.levels();
        self.factory.tick_to(now).expect("底座时钟应单调");
        if self.levels() != before {
            ctx.emit(PowerChanged);
            ctx.changed();
        }
        self.next(now)
    }
    fn command(&mut self, now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let s = std::str::from_utf8(payload).map_err(|_| "电力命令编码")?;
        let words = s.split_ascii_whitespace().collect::<Vec<_>>();
        let [op, x, y, z, args @ ..] = words.as_slice() else {
            return Err("缺少操作和坐标".into());
        };
        let coord = |s: &str| s.parse::<i32>().map_err(|_| "坐标无效");
        let p = BlockPos::new(coord(x)?, coord(y)?, coord(z)?);
        match (*op, args) {
            ("place", [key]) => self.edit(now, p, Some(key))?,
            ("remove", []) => {
                if !self.blocks.contains_key(&p) {
                    return Err("位置无电力方块".into());
                }
                self.factory.tick_to(now)?;
                let returned = self.levels().get(&p).copied().unwrap_or(0);
                self.edit(now, p, None)?;
                return Ok(returned.to_le_bytes().to_vec());
            }
            ("fuel", [key, qty]) => {
                let id = self
                    .items
                    .id(key.strip_prefix("base:").unwrap_or(key))
                    .ok_or("未知燃料")?;
                let n = qty.parse().map_err(|_| "燃料数量无效")?;
                let used = site::insert_fuel(&mut self.factory, p, id.0, n);
                if used == 0 {
                    return Err("不能投料".into());
                }
                return Ok(used.to_le_bytes().to_vec());
            }
            _ => return Err("不支持的方块电网命令".into()),
        }
        Ok(vec![])
    }
    fn snapshot(&self) -> PowerReading {
        PowerReading {
            blocks: self.blocks.clone(),
            energy: self.levels(),
        }
    }
    fn save(&self) -> Vec<u8> {
        let levels = self.levels();
        let mut w = Writer::new();
        w.u64(self.factory.plant.now_ms())
            .u32(self.blocks.len() as u32);
        for p in &self.installed {
            w.pos(*p)
                .str(&self.blocks[p])
                .u64(levels.get(p).copied().unwrap_or(0));
        }
        w.finish()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != 1 {
            return Err("未知方块电网版本".into());
        }
        let mut r = Reader::new(bytes);
        let mut s = Self::new()?;
        let now = r.u64()?;
        s.factory.tick_to(now)?;
        for _ in 0..r.u32()? {
            let p = r.pos()?;
            let name = r.str()?;
            let energy = r.u64()?;
            if energy > 0 {
                s.factory.power.park(p, energy);
            }
            s.edit(now, p, Some(name))?;
            let actual = s
                .factory
                .generator_view(p)
                .map(|v| v.fuel)
                .or_else(|| s.factory.storage_view(p).map(|v| v.stored))
                .unwrap_or(0);
            if actual != energy {
                return Err("存档电量与设备容量不符".into());
            }
        }
        if !r.is_empty() {
            return Err("方块电网存档尾部多余".into());
        }
        Ok(s)
    }
}
