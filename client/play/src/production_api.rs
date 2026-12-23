//! 世界命令和只读诊断。底座快照始终可用，工厂快照与命令随 `factory` 特性提供。

use crate::base_state::BaseSnapshot;
use crate::game::VoxelGame;
use mw_runtime::{CommandError, Receipt};

#[cfg(feature = "factory")]
use crate::production::PlayState;
#[cfg(feature = "factory")]
use mw_mod_fluidfield::FluidFieldSnapshot;
#[cfg(feature = "factory")]
use mw_mod_machine::MACHINE_ID;
#[cfg(feature = "factory")]
use mw_mod_power::BLOCK_POWER_ID;
#[cfg(feature = "factory")]
use mw_mod_structure::StructureSnapshot;
#[cfg(feature = "factory")]
use mw_runtime::sites::parse;
#[cfg(feature = "factory")]
use mw_runtime::RawCmd;
#[cfg(feature = "factory")]
use mw_world::BlockPos;

/// 桌面工场的快照，来自正在推进的设备和库存。
///
/// 工厂按 50 毫秒一拍推进，两拍之间 `now_ms` 是世界时刻，设备数据停在上一拍。
#[cfg(feature = "factory")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductionSnapshot {
    pub now_ms: u64,
    pub machines: usize,
    pub furnaces: Vec<mw_mod_machine::FurnaceDiag>,
    pub racks: Vec<mw_mod_machine::RackDiag>,
    pub power_terminals: usize,
    pub fuel: u64,
    pub stored: u64,
    pub structures: StructureSnapshot,
    pub items_in_transit: u32,
    pub fluid_in_transit: u32,
    pub network_devices: usize,
    pub fields: FluidFieldSnapshot,
    pub loose_items: u64,
}

#[cfg(feature = "factory")]
impl PlayState {
    pub fn snapshot(&self, now_ms: u64) -> ProductionSnapshot {
        let loose_items = self
            .base
            .loose
            .all()
            .iter()
            .map(|d| u64::from(d.count))
            .sum();
        #[cfg(feature = "vault")]
        let network_devices = self.vault.as_ref().map_or(0, |v| v.site().verdicts().len());
        #[cfg(not(feature = "vault"))]
        let network_devices = 0;
        let Some(f) = self.factory.as_ref() else {
            return ProductionSnapshot {
                now_ms,
                machines: 0,
                furnaces: Vec::new(),
                racks: Vec::new(),
                power_terminals: 0,
                fuel: 0,
                stored: 0,
                structures: StructureSnapshot::default(),
                items_in_transit: 0,
                fluid_in_transit: 0,
                network_devices,
                fields: FluidFieldSnapshot::default(),
                loose_items,
            };
        };
        let factory = &f.industry.shop.factory;
        let power = &factory.power;
        let plant = &factory.plant;
        let terminals = power.positions();
        let (mut fuel, mut stored) = (0u64, 0u64);
        for &at in &terminals {
            if let Some(g) = power.generator_view(plant.grid(), plant.flows(), at) {
                fuel = fuel.saturating_add(g.fuel);
            }
            if let Some(b) = power.storage_view(plant.grid(), plant.flows(), at) {
                stored = stored.saturating_add(b.stored);
            }
        }
        let (furnaces, racks) = f.thermal.snapshot();
        ProductionSnapshot {
            furnaces,
            racks,
            now_ms,
            fuel,
            stored,
            power_terminals: terminals.len(),
            machines: factory.machines.positions().len(),
            structures: f.structures.snapshot(),
            fields: f
                .industry
                .wells
                .as_ref()
                .map(|w| w.snapshot())
                .unwrap_or_default(),
            items_in_transit: f.industry.pipes().in_transit(),
            fluid_in_transit: f.industry.fluid_pipes().in_transit(),
            network_devices,
            loose_items,
        }
    }

    /// 把工厂推进到世界现在的时刻。工厂平时最多落后一拍，存档须与世界同刻。
    pub(crate) fn settle_factory(&mut self) {
        let owed = self.beat.settle();
        if let Some(f) = self.factory.as_mut().filter(|_| owed > 0) {
            if let Err(e) = f.advance(owed) {
                eprintln!("存档前工场推进失败：{e}");
            }
        }
    }

    /// 把方块变化交给工厂，返回拆掉的机器、储罐与管线里掉出来的东西。
    pub(crate) fn factory_events(
        &mut self,
        world: &mw_world::World,
        registry: &dyn mw_world::BlockRegistry,
        device: &[mw_world::WorldEvent],
        all: &[mw_world::WorldEvent],
    ) -> Vec<crate::dropped::Dropped> {
        let Some(factory) = self.factory.as_mut() else {
            return Vec::new();
        };
        let mut chests = crate::factory_state::ChestsAdapter {
            chests: &mut self.base.chests,
            ports: self.base.locks.ports().clone(),
            vacuum: registry.lookup(mw_factory_host::VACUUM_BLOCK),
            furnaces: Some(&mut self.base.furnaces),
        };
        crate::factory_state::into_base_drops(factory.on_events_with_chests(
            world,
            device,
            all,
            &mut chests,
        ))
    }

    /// 载具和大环上的方块变化，坐标是口袋坐标，返回掉出来的东西。
    /// `world` 的附页里已经是新的方块，见 `mw_factory_host` 的 `aboard`。
    pub(crate) fn aboard_events(
        &mut self,
        world: &mw_world::World,
        registry: &dyn mw_world::BlockRegistry,
        events: &[mw_world::WorldEvent],
    ) -> Vec<crate::dropped::Dropped> {
        // 新放下的漏斗没开过窗口也要能吸料。
        crate::hopper::on_events(&mut self.base, world, registry, events);
        let Some(factory) = self.factory.as_mut() else {
            return Vec::new();
        };
        let mut chests = crate::factory_state::ChestsAdapter {
            chests: &mut self.base.chests,
            ports: self.base.locks.ports().clone(),
            vacuum: registry.lookup(mw_factory_host::VACUUM_BLOCK),
            furnaces: Some(&mut self.base.furnaces),
        };
        crate::factory_state::into_base_drops(factory.aboard_changed(world, events, &mut chests))
    }

    pub fn apply_command(&mut self, cmd: &RawCmd) -> Result<Vec<u8>, String> {
        let f = self.factory.as_mut().ok_or("当前未启用工厂玩法包")?;
        let text = std::str::from_utf8(&cmd.payload).map_err(|_| "需要文本操作")?;
        let words: Vec<_> = text.split_ascii_whitespace().collect();
        if cmd.target == MACHINE_ID && words.first() != Some(&"insert") {
            // 用工厂自己的时钟：它可能落后世界不到一拍。
            return f.thermal.command(f.industry.now_ms(), &cmd.payload);
        }
        let [op, x, y, z, key, n] = words.as_slice() else {
            return Err("需要操作、坐标、物品名和数量".into());
        };
        let pos = BlockPos::new(parse(x)?, parse(y)?, parse(z)?);
        let key = key.strip_prefix("base:").unwrap_or(key);
        let n: u32 = parse(n)?;
        if n == 0 {
            return Err("数量须为正".into());
        }
        let accepted = match (cmd.target.as_str(), *op) {
            (BLOCK_POWER_ID, "fuel") => f.industry.add_fuel(pos, key, n),
            (MACHINE_ID, "insert") => {
                let id = f.industry.items().id(key).ok_or("未知物品")?;
                f.industry
                    .with_machine(pos, |m| m.input.insert(id.0, n))
                    .ok_or("未知机器")?
            }
            _ => return Err("不支持的工场操作".into()),
        };
        Ok(accepted.to_le_bytes().to_vec())
    }
}

impl VoxelGame {
    /// 底座只读摘要（无工厂依赖）。
    pub fn base_snapshot(&self) -> BaseSnapshot {
        self.dim
            .simulation
            .state()
            .base
            .snapshot(self.dim.simulation.now_ms())
    }

    /// 运行中各模块的只读状态。
    #[cfg(feature = "factory")]
    pub fn production_snapshot(&self) -> ProductionSnapshot {
        self.dim.simulation.snapshot()
    }

    /// 生成新操作时读取修订号。
    pub fn production_revision(&self, id: &str) -> Option<u64> {
        self.dim.simulation.revision(id)
    }

    /// 本机受信宿主的回放入口。fuel 和 insert 的回执是实际接受量，小端 u32。
    pub fn production_command(&mut self, cmd: mw_runtime::RawCmd) -> Result<Receipt, CommandError> {
        self.dim.simulation.submit(cmd)
    }
}
