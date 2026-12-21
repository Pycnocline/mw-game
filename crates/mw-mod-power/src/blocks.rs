//! 方块电网的无窗口宿主。设备位置和燃料按稳定名称持久化，复用桌面现场的布线入口。
use crate::site;
use mw_content::default_items;
use mw_content::Content;
use mw_items::ItemRegistry;
use mw_machine::{register_machine_blocks, Factory, Plant};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_runtime::{BuildError, Builder, Context, Module, Reader, System, Wake, Writer};
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::collections::BTreeMap;

#[cfg(test)]
mod restore_tests;
mod wiring;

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
    wiring: Option<wiring::Wiring>,
}

enum BlockCmd<'a> {
    Place(BlockPos, &'a str),
    Remove(BlockPos),
    Fuel(BlockPos, u32, u32),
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
        let (items, recipes) = default_items().map_err(|e| format!("{e:?}"))?;
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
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

    fn parse_command<'a>(&self, payload: &'a [u8]) -> Result<BlockCmd<'a>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "电力命令编码")?;
        let mut words = text.split_ascii_whitespace();
        let (Some(op), Some(x), Some(y), Some(z)) =
            (words.next(), words.next(), words.next(), words.next())
        else {
            return Err("缺少操作和坐标".into());
        };
        let coord = |s: &str| s.parse::<i32>().map_err(|_| "坐标无效");
        let p = BlockPos::new(coord(x)?, coord(y)?, coord(z)?);
        match (op, words.next(), words.next(), words.next()) {
            ("place", Some(key), None, None) => {
                check(p)?;
                if !BLOCKS.contains(&key) {
                    return Err("未知电力方块或位置已占用".into());
                }
                Ok(BlockCmd::Place(p, key))
            }
            ("remove", None, None, None) => Ok(BlockCmd::Remove(p)),
            ("fuel", Some(key), Some(qty), None) => {
                let id = self
                    .items
                    .id(key.strip_prefix("base:").unwrap_or(key))
                    .ok_or("未知燃料")?;
                let n = qty.parse().map_err(|_| "燃料数量无效")?;
                Ok(BlockCmd::Fuel(p, id.0, n))
            }
            _ => Err("不支持的方块电网命令".into()),
        }
    }

    fn queue_edit(&mut self, now: u64, p: BlockPos, name: Option<&str>) -> Result<(), String> {
        check(p)?;
        let id = if let Some(key) = name {
            if !BLOCKS.contains(&key) || self.blocks.contains_key(&p) {
                return Err("未知电力方块或位置已占用".into());
            }
            let id = self.reg.lookup(key).ok_or("未登记的方块")?;
            self.factory.tick_to(now)?;
            if !self.world.is_loaded(p.chunk()) {
                self.world.insert_chunk(p.chunk(), Chunk::default());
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
        Ok(())
    }

    fn apply_edits(&mut self) {
        let mut events = self.world.drain_events();
        // 本域只装入空区块。设备按写入顺序登记，不能再扫描整块、按坐标二次登记。
        events.retain(|e| matches!(e, mw_world::WorldEvent::BlockChanged { .. }));
        site::apply(&mut self.factory, &self.world, &events);
    }

    fn edit(&mut self, now: u64, p: BlockPos, name: Option<&str>) -> Result<(), String> {
        self.queue_edit(now, p, name)?;
        self.apply_edits();
        if name.is_none() && !self.blocks.keys().any(|k| k.chunk() == p.chunk()) {
            self.world.remove_chunk(p.chunk());
            self.world.drain_events();
        }
        Ok(())
    }

    fn levels(&self) -> BTreeMap<BlockPos, u64> {
        self.energies().into_iter().collect()
    }

    // 按坐标有序，只用于推进前后比较，不必建成树。
    fn energies(&self) -> Vec<(BlockPos, u64)> {
        let grid = self.factory.plant.grid();
        self.factory.power.energy_levels(grid)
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
        let before = self.energies();
        self.factory.tick_to(now).expect("底座时钟应单调");
        if self.energies() != before {
            ctx.emit(PowerChanged);
            ctx.changed();
        }
        self.next(now)
    }
    fn preflight_command(&self, _: u64, _: u64, payload: &[u8]) -> Result<(), String> {
        self.parse_command(payload).map(drop)
    }
    fn command(&mut self, now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        match self.parse_command(payload)? {
            BlockCmd::Place(p, key) => self.edit(now, p, Some(key))?,
            BlockCmd::Remove(p) => {
                if !self.blocks.contains_key(&p) {
                    return Err("位置无电力方块".into());
                }
                self.factory.tick_to(now)?;
                let returned = self.levels().get(&p).copied().unwrap_or(0);
                self.edit(now, p, None)?;
                return Ok(returned.to_le_bytes().to_vec());
            }
            BlockCmd::Fuel(p, id, n) => {
                let used = site::insert_fuel(&mut self.factory, p, id, n);
                if used == 0 {
                    return Err("不能投料".into());
                }
                return Ok(used.to_le_bytes().to_vec());
            }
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
        let mut expected = Vec::new();
        for _ in 0..r.u32()? {
            let p = r.pos()?;
            let name = r.str()?;
            let energy = r.u64()?;
            if energy > 0 {
                s.factory.power.park(p, energy);
            }
            s.queue_edit(now, p, Some(name))?;
            expected.push(energy);
        }
        if !r.is_empty() {
            return Err("方块电网存档尾部多余".into());
        }
        // 所有记录都在同一游戏毫秒。按原安装顺序一次性接线，避免逐格重建网络。
        s.apply_edits();
        for (&p, energy) in s.installed.iter().zip(expected) {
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
        Ok(s)
    }
}
