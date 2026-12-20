//! 工厂玩法包的准星信息行：机器状态、进度、能耗、槽位与储罐液体摘要。

use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use mw_items::{ItemId, ItemRegistry};
use mw_machine::{Block, Machine, MachineView, Status};
use mw_power::{TermStatus, Wait};
use mw_world::BlockPos;

/// 已登记液体的本地化名。
fn fluid_name(key: &str) -> Option<String> {
    let lang_key = match key {
        "water" => "play.fluid.water",
        "hydrogen" => "play.fluid.hydrogen",
        "oxygen" => "play.fluid.oxygen",
        "crude_oil" => "play.fluid.crude_oil",
        "light_gas" => "play.fluid.light_gas",
        "naphtha" => "play.fluid.naphtha",
        "light_oil" => "play.fluid.light_oil",
        "heavy_oil" => "play.fluid.heavy_oil",
        "bitumen" => "play.fluid.bitumen",
        _ => return None,
    };
    Some(crate::i18n::tr(lang_key))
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
        let mut tanks = tank("play.factory.tank_in", &m.tanks_in);
        tanks.extend(tank("play.factory.tank_out", &m.tanks_out));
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
            .dim
            .simulation
            .revision(mw_mod_machine::MACHINE_ID)
            .is_none()
        {
            return Vec::new();
        }
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return Vec::new();
        };
        let Some(m) = factory.industry.read_machine(pos, MachineRows::of) else {
            return Vec::new();
        };
        let item_name = |i: u32| {
            crate::dropped::item_def(items, i)
                .map_or_else(|| format!("#{i}"), crate::i18n::item_def_name)
        };
        let mut rows = vec![LookLine::brief(status_line(m.status, &item_name))];
        rows.extend(m.progress.map(LookLine::detail));
        let energy_s = (m.energy / 1000).to_string();
        rows.push(LookLine::detail(crate::i18n::tr_args(
            "play.factory.energy",
            &[("energy", &energy_s)],
        )));
        let stacks = |tag_key: &str, v: &[(u32, u32)]| -> Vec<LookLine> {
            let tag = crate::i18n::tr(tag_key);
            v.iter()
                .map(|&(i, n)| {
                    let (name, count) = (item_name(i), n.to_string());
                    LookLine::detail(crate::i18n::tr_args(
                        "play.factory.slot_row",
                        &[("tag", &tag), ("name", &name), ("count", &count)],
                    ))
                })
                .collect()
        };
        rows.extend(stacks("play.factory.slot_in", &m.inputs));
        rows.extend(stacks("play.factory.slot_out", &m.outputs));
        for (tag_key, n, fluid, amount, cap) in &m.tanks {
            let tag = crate::i18n::tr(tag_key);
            let name = fluid.map_or_else(
                || crate::i18n::tr("play.factory.empty"),
                |f| self.fluid_text(f),
            );
            let (n_s, amount_s, cap_s) = (n.to_string(), amount.to_string(), cap.to_string());
            rows.push(LookLine::detail(crate::i18n::tr_args(
                "play.factory.tank_row",
                &[
                    ("tag", &tag),
                    ("n", &n_s),
                    ("name", &name),
                    ("amount", &amount_s),
                    ("cap", &cap_s),
                ],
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
        let cap_s = tank.capacity().to_string();
        let text = match tank.contents() {
            Some((fluid, n)) => {
                let (name, amount_s) = (self.fluid_text(fluid), n.to_string());
                crate::i18n::tr_args(
                    "play.factory.tank_amount",
                    &[("name", &name), ("amount", &amount_s), ("cap", &cap_s)],
                )
            }
            None => crate::i18n::tr_args("play.factory.tank_empty", &[("cap", &cap_s)]),
        };
        vec![LookLine::brief(text)]
    }

    /// 液体的显示：本地化名加完整 id，没有译名时只显示 id。
    pub(crate) fn fluid_text(&self, fluid: u32) -> String {
        let Some(key) = self
            .dim
            .simulation
            .state()
            .factory
            .as_ref()
            .and_then(|f| f.industry.fluid_key(fluid))
        else {
            let id_s = fluid.to_string();
            return crate::i18n::tr_args("play.fluid.unknown", &[("id", &id_s)]);
        };
        match fluid_name(key) {
            Some(name) => {
                crate::i18n::tr_args("play.fluid.named", &[("name", &name), ("key", key)])
            }
            None => format!("base:{key}"),
        }
    }
}

/// 机器状态的一行字。`item` 把物品编号换成名字。
pub(crate) fn status_line(status: Status, item: &dyn Fn(u32) -> String) -> String {
    match status {
        Status::Running => crate::i18n::tr("play.factory.running"),
        Status::Paused(w) => {
            let reason = wait_text(w);
            crate::i18n::tr_args("play.factory.paused", &[("reason", &reason)])
        }
        Status::Idle(b) => {
            let reason = block_text(b, item);
            crate::i18n::tr_args("play.factory.idle", &[("reason", &reason)])
        }
    }
}

/// 潜行时多给的一行：最靠前的批次进度。
pub(crate) fn progress_line(view: &dyn MachineView) -> Option<String> {
    let b = view.batches().into_iter().next()?;
    let (cur_s, total_s) = (b.progress_ms.to_string(), b.duration_ms.to_string());
    Some(crate::i18n::tr_args(
        "play.look.furnace.progress",
        &[("cur", &cur_s), ("total", &total_s)],
    ))
}

fn wait_text(w: Wait) -> String {
    let key = match w {
        Wait::None => "play.factory.wait.none",
        Wait::Status(TermStatus::Overvoltage) => "play.factory.wait.overvoltage",
        Wait::Status(TermStatus::TierTooLow | TermStatus::TierConflict) => "play.factory.wait.tier",
        Wait::Status(TermStatus::NoSupply) | Wait::NoPath => "play.factory.wait.no_supply",
        Wait::Status(TermStatus::Ok) | Wait::SourceShort => "play.factory.wait.short",
        Wait::PortLimit => "play.factory.wait.port_limit",
        Wait::Link(_) => "play.factory.wait.overload",
    };
    crate::i18n::tr(key)
}

fn block_text(b: Block, item: &dyn Fn(u32) -> String) -> String {
    match b {
        Block::NoOrder => crate::i18n::tr("play.factory.block.no_order"),
        Block::TierTooLow => crate::i18n::tr("play.factory.block.tier_low"),
        Block::MissingInput(i) => {
            let name = item(i);
            crate::i18n::tr_args("play.factory.block.missing_input", &[("name", &name)])
        }
        Block::OutputFull(i) => {
            let name = item(i);
            crate::i18n::tr_args("play.factory.block.output_full", &[("name", &name)])
        }
        Block::SlotsBusy => crate::i18n::tr("play.factory.block.slots_busy"),
        Block::MissingFluid(_) => crate::i18n::tr("play.factory.block.missing_fluid"),
        Block::FluidFull(_) => crate::i18n::tr("play.factory.block.fluid_full"),
    }
}
