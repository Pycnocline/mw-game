//! 工厂玩法包的准星信息行：机器状态、进度、能耗、槽位与储罐液体摘要。

use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use mw_items::{ItemId, ItemRegistry};
use mw_machine::{Block, Machine, MachineView, Status};
use mw_power::{TermStatus, Wait};
use mw_world::BlockPos;

/// 已登记液体的中文名。
fn fluid_name(key: &str) -> Option<&'static str> {
    Some(match key {
        "water" => "水",
        "hydrogen" => "氢气",
        "oxygen" => "氧气",
        "crude_oil" => "原油",
        "light_gas" => "轻质气体",
        "naphtha" => "石脑油",
        "light_oil" => "轻油",
        "heavy_oil" => "重油",
        "bitumen" => "沥青",
        _ => return None,
    })
}

/// 机器上要显示的原始数据：状态、进度、能耗、输入输出槽、流体罐。
struct MachineRows {
    status: Status,
    progress: Option<String>,
    energy: u64,
    inputs: Vec<(u32, u32)>,
    outputs: Vec<(u32, u32)>,
    tanks: Vec<(&'static str, usize, Option<u32>, u32, u32)>,
}

impl MachineRows {
    fn of(m: &Machine) -> Self {
        let tank =
            |tag: &'static str,
             list: &[mw_logistics::client::Shared<mw_logistics::store::Tank>]| {
                list.iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let t = t.read().unwrap_or_else(|e| e.into_inner());
                        let fluid = t.contents().map(|(f, _)| f);
                        (tag, i + 1, fluid, t.amount(), t.capacity())
                    })
                    .collect::<Vec<_>>()
            };
        let mut tanks = tank("输入", &m.tanks_in);
        tanks.extend(tank("输出", &m.tanks_out));
        Self {
            status: m.status(),
            progress: progress_line(m),
            energy: m.energy_used(),
            inputs: m.input.items(),
            outputs: m.output.items(),
            tanks,
        }
    }
}

impl VoxelGame {
    /// 只读读取机器的准星摘要行；工厂未启用或模块停用时返回空列表。
    pub(crate) fn factory_machine_lines(
        &self,
        pos: BlockPos,
        items: &ItemRegistry,
    ) -> Vec<LookLine> {
        if self
            .simulation
            .revision(mw_mod_machine::MACHINE_ID)
            .is_none()
        {
            return Vec::new();
        }
        let Some(factory) = self.simulation.state().factory.as_ref() else {
            return Vec::new();
        };
        let Some(m) = factory.industry.read_machine(pos, MachineRows::of) else {
            return Vec::new();
        };
        let item_name = |i: u32| {
            crate::dropped::item_def(items, i).map_or_else(|| format!("#{i}"), |d| d.name.clone())
        };
        let mut rows = vec![LookLine::brief(status_line(m.status, &item_name))];
        rows.extend(m.progress.map(LookLine::detail));
        rows.push(LookLine::detail(format!(
            "累计耗能 {} 单位",
            m.energy / 1000
        )));
        let stacks = |tag: &str, v: &[(u32, u32)]| -> Vec<LookLine> {
            v.iter()
                .map(|&(i, n)| LookLine::detail(format!("{tag}：{} × {n}", item_name(i))))
                .collect()
        };
        rows.extend(stacks("输入槽", &m.inputs));
        rows.extend(stacks("输出槽", &m.outputs));
        for (tag, n, fluid, amount, cap) in &m.tanks {
            let name = fluid.map_or_else(|| "空".to_string(), |f| self.fluid_text(f));
            rows.push(LookLine::detail(format!(
                "{tag}罐 {n}：{name} {amount} / {cap}"
            )));
        }
        let _ = ItemId(0);
        rows
    }

    /// 储罐的液体摘要：种类和量。
    pub(crate) fn factory_tank_lines(&mut self, pos: BlockPos) -> Vec<LookLine> {
        let Some(tank) = self.tank_at(pos) else {
            return Vec::new();
        };
        let tank = tank.read().unwrap_or_else(|e| e.into_inner());
        let text = match tank.contents() {
            Some((fluid, n)) => {
                format!("{} {n} / {} 毫升", self.fluid_text(fluid), tank.capacity())
            }
            None => format!("空罐 0 / {} 毫升", tank.capacity()),
        };
        vec![LookLine::brief(text)]
    }

    /// 液体的显示：中文名加完整 id，例如“水（base:water）”。没有中文名时只显示 id。
    pub(crate) fn fluid_text(&self, fluid: u32) -> String {
        let Some(key) = self
            .simulation
            .state()
            .factory
            .as_ref()
            .and_then(|f| f.industry.fluid_key(fluid))
        else {
            return format!("液体 #{fluid}");
        };
        match fluid_name(key) {
            Some(name) => format!("{name}（base:{key}）"),
            None => format!("base:{key}"),
        }
    }
}

/// 机器状态的一行字。`item` 把物品编号换成名字。
pub(crate) fn status_line(status: Status, item: &dyn Fn(u32) -> String) -> String {
    match status {
        Status::Running => "运行中".into(),
        Status::Paused(w) => format!("暂停：{}", wait_text(w)),
        Status::Idle(b) => format!("空闲：{}", block_text(b, item)),
    }
}

/// 潜行时多给的一行：最靠前的批次进度。
pub(crate) fn progress_line(view: &dyn MachineView) -> Option<String> {
    let b = view.batches().into_iter().next()?;
    Some(format!("进度 {} / {} 毫秒", b.progress_ms, b.duration_ms))
}

fn wait_text(w: Wait) -> &'static str {
    match w {
        Wait::None => "等待",
        Wait::Status(TermStatus::Overvoltage) => "过压隔离",
        Wait::Status(TermStatus::TierTooLow | TermStatus::TierConflict) => "电压等级不符",
        Wait::Status(TermStatus::NoSupply) | Wait::NoPath => "没有供电",
        Wait::Status(TermStatus::Ok) | Wait::SourceShort => "电力不足",
        Wait::PortLimit => "接口功率不足",
        Wait::Link(_) => "线路过载",
    }
}

fn block_text(b: Block, item: &dyn Fn(u32) -> String) -> String {
    match b {
        Block::NoOrder => "没有订单".into(),
        Block::TierTooLow => "机器等级太低".into(),
        Block::MissingInput(i) => format!("缺少 {}", item(i)),
        Block::OutputFull(i) => format!("{} 输出满了", item(i)),
        Block::SlotsBusy => "工位都在忙".into(),
        Block::MissingFluid(_) => "缺少流体".into(),
        Block::FluidFull(_) => "流体槽满了".into(),
    }
}
