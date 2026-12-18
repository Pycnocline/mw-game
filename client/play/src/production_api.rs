//! 世界命令和只读诊断，同步借用入口继续服务本机界面。
use crate::game::VoxelGame;
use crate::production::Production;
use mw_mod_fluidfield::FluidFieldSnapshot;
use mw_mod_machine::MACHINE_ID;
use mw_mod_power::BLOCK_POWER_ID;
use mw_mod_structure::StructureSnapshot;
use mw_runtime::sites::parse;
use mw_runtime::{CommandError, RawCmd, Receipt};
use mw_world::BlockPos;

/// 桌面工场的同刻快照，来自正在推进的设备和库存。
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

impl Production {
    pub fn snapshot(&self, now_ms: u64) -> ProductionSnapshot {
        let factory = &self.industry.shop.factory;
        let power = &factory.power;
        let plant = &factory.plant;
        let terminals = power.positions();
        let mut fuel = 0u64;
        let mut stored = 0u64;
        for &at in &terminals {
            if let Some(g) = power.generator_view(plant.grid(), plant.flows(), at) {
                fuel = fuel.saturating_add(g.fuel);
            }
            if let Some(b) = power.storage_view(plant.grid(), plant.flows(), at) {
                stored = stored.saturating_add(b.stored);
            }
        }
        let (furnaces, racks) = self.thermal.snapshot();
        ProductionSnapshot {
            furnaces,
            racks,
            now_ms,
            fuel,
            stored,
            power_terminals: terminals.len(),
            machines: factory.machines.positions().len(),
            structures: self.structures.snapshot(),
            fields: self
                .industry
                .wells
                .as_ref()
                .map(|w| w.snapshot())
                .unwrap_or_default(),
            items_in_transit: self.industry.pipes().in_transit(),
            fluid_in_transit: self.industry.fluid_pipes().in_transit(),
            network_devices: self.vault.site().verdicts().len(),
            loose_items: self.loose.all().iter().map(|d| u64::from(d.count)).sum(),
        }
    }

    pub fn apply_command(&mut self, cmd: &RawCmd, now: u64) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(&cmd.payload).map_err(|_| "需要文本操作")?;
        let words: Vec<_> = text.split_ascii_whitespace().collect();
        if cmd.target == MACHINE_ID && words.first() != Some(&"insert") {
            return self.thermal.command(now, &cmd.payload);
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
            (BLOCK_POWER_ID, "fuel") => self.industry.add_fuel(pos, key, n),
            (MACHINE_ID, "insert") => {
                let id = self.industry.items().id(key).ok_or("未知物品")?;
                self.industry
                    .with_machine(pos, |m| m.input.insert(id.0, n))
                    .ok_or("未知机器")?
            }
            _ => return Err("不支持的工场操作".into()),
        };
        Ok(accepted.to_le_bytes().to_vec())
    }
}

impl VoxelGame {
    /// 运行中各模块的只读状态。
    pub fn production_snapshot(&self) -> ProductionSnapshot {
        self.simulation.snapshot()
    }

    /// 生成新操作时读取修订号。
    pub fn production_revision(&self, id: &str) -> Option<u64> {
        self.simulation.revision(id)
    }

    /// 本机受信宿主的回放入口。fuel 和 insert 的回执是实际接受量，小端 u32。
    pub fn production_command(&mut self, cmd: RawCmd) -> Result<Receipt, CommandError> {
        self.simulation.submit(cmd)
    }
}
