//! 工厂玩法包的准星信息行：机器状态、进度、能耗、槽位与储罐液体摘要。

use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use crate::look_remote::Content;
use crate::window_text::{progress_text, status_text};
use mw_factory_host::MachineWindow;
use mw_items::ItemRegistry;
use mw_machine::Machine;
use mw_world::BlockPos;

/// 已登记液体的本地化名。
pub(crate) fn fluid_name(key: &str) -> Option<String> {
    let lang_key = format!("play.fluid.{key}");
    let name = crate::i18n::tr(&lang_key);
    (name != lang_key).then_some(name)
}

/// 机器上要显示的流体罐：标签键、序号、液体、现量、容量。
type TankRow = (&'static str, usize, Option<u32>, u32, u32);

fn tank_rows(m: &Machine) -> Vec<TankRow> {
    let tank = |tag: &'static str,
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
    tanks
}

pub(crate) fn item_name(items: &ItemRegistry, key: &str) -> String {
    items
        .id(key)
        .and_then(|id| crate::dropped::item_def(items, id.0))
        .map_or_else(|| key.to_owned(), crate::i18n::item_def_name)
}

impl VoxelGame {
    /// 机器窗口的状态行，和准星信息、联机窗口用同一套原因；那里没有机器为 `None`。
    pub fn machine_status(&self, pos: BlockPos, items: &ItemRegistry) -> Option<String> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        let w = factory.machine_window(pos, 0)?;
        Some(status_text(&w, &|key| item_name(items, key)))
    }

    /// 单机读计量表、断电记录仪或蓄能站的窗口内容；都不是为 `None`。
    pub fn readout_window(&self, pos: BlockPos) -> Option<crate::MachineWindow> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        (factory.industry.is_meter(pos)
            || factory.is_outage_recorder(pos)
            || factory.pumped_at(pos).is_some())
        .then(|| factory.machine_window(pos, 0))?
    }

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
        if let Some(Content::Machine(w)) = self.looked_content(pos) {
            return self.window_lines(w, items);
        }
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return Vec::new();
        };
        // 状态、进度、能耗与槽位和联机窗口共用同一份 `MachineWindow`。
        let Some(w) = factory.machine_window(pos, 0) else {
            return Vec::new();
        };
        let tanks = factory
            .industry
            .read_machine(pos, tank_rows)
            .unwrap_or_default();
        let mut rows = self.window_lines(&w, items);
        if w.meter.is_some() || w.outages.is_some() || w.pumped.is_some() {
            return rows;
        }
        for (tag_key, n, fluid, amount, cap) in &tanks {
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
        let faces = factory
            .industry
            .read_machine(pos, crate::quick_machine::face_summary);
        rows.extend(faces.flatten().map(LookLine::detail));
        rows
    }

    /// 只凭机器窗口内容就能写出的行，单机和联机共用。
    fn window_lines(&self, w: &MachineWindow, items: &ItemRegistry) -> Vec<LookLine> {
        let item_name = |key: &str| item_name(items, key);
        let mut rows = vec![LookLine::brief(status_text(w, &item_name))];
        rows.extend(
            crate::window_text::pumped_lines(w)
                .into_iter()
                .map(LookLine::detail),
        );
        rows.extend(
            crate::window_text::meter_lines(w)
                .into_iter()
                .map(LookLine::detail),
        );
        if w.meter.is_some() || w.outages.is_some() || w.pumped.is_some() {
            return rows;
        }
        rows.extend(progress_text(w).map(LookLine::detail));
        if let Some(g) = &w.generator {
            let (now, max) = (g.output.0.to_string(), g.output.1.to_string());
            rows.push(LookLine::detail(crate::i18n::tr_args(
                "play.factory.gen_output",
                &[("now", &now), ("max", &max)],
            )));
            if !g.free {
                let (fuel, cap) = ((g.fuel.0 / 1000).to_string(), (g.fuel.1 / 1000).to_string());
                rows.push(LookLine::detail(crate::i18n::tr_args(
                    "play.factory.gen_fuel",
                    &[("fuel", &fuel), ("cap", &cap)],
                )));
            }
        }
        let energy_s = (w.energy / 1000).to_string();
        rows.push(LookLine::detail(crate::i18n::tr_args(
            "play.factory.energy",
            &[("energy", &energy_s)],
        )));
        let stacks = |tag_key: &str, v: &[(String, u32)]| -> Vec<LookLine> {
            let tag = crate::i18n::tr(tag_key);
            v.iter()
                .map(|(key, n)| {
                    let (name, count) = (item_name(key), n.to_string());
                    LookLine::detail(crate::i18n::tr_args(
                        "play.factory.slot_row",
                        &[("tag", &tag), ("name", &name), ("count", &count)],
                    ))
                })
                .collect()
        };
        rows.extend(stacks("play.factory.slot_in", &w.inputs));
        rows.extend(stacks("play.factory.slot_out", &w.outputs));
        rows
    }

    /// 贴了读数件的机器、储罐或箱子：现量、容量与百分比。
    pub(crate) fn factory_readout_line(&mut self, pos: BlockPos) -> Option<LookLine> {
        let industry = &self.dim.simulation.state().factory.as_ref()?.industry;
        if !industry.covers.shows_readout(pos) {
            return None;
        }
        let machine = industry.machine_stock(pos);
        let (value, capacity) = machine
            .or_else(|| {
                let tank = self.tank_at(pos)?;
                let tank = tank.read().unwrap_or_else(|e| e.into_inner());
                Some((tank.amount(), tank.capacity()))
            })
            .or_else(|| {
                let chest = self.chest_at(pos)?;
                crate::factory_state::chest_fill(chest)
            })?;
        let shown = mw_logistics::logistics_machine_covers_later::readout(value, capacity);
        let [value, cap, percent] = [shown.value, capacity, shown.percent].map(|n| n.to_string());
        Some(LookLine::brief(crate::i18n::tr_args(
            "play.factory.readout",
            &[("value", &value), ("cap", &cap), ("percent", &percent)],
        )))
    }

    /// 储罐的液体摘要：种类和量。
    pub(crate) fn factory_tank_lines(&mut self, pos: BlockPos) -> Vec<LookLine> {
        if let Some(Content::Tank(t)) = self.looked_content(pos) {
            return t
                .cells
                .get(usize::from(t.at))
                .map(|c| {
                    let name = c.fluid.as_deref().map(|k| {
                        crate::look_factory::fluid_name(k).unwrap_or_else(|| k.to_owned())
                    });
                    tank_line(name, c.amount.into(), c.capacity.into())
                })
                .into_iter()
                .collect();
        }
        let Some(tank) = self.tank_at(pos) else {
            return Vec::new();
        };
        let tank = tank.read().unwrap_or_else(|e| e.into_inner());
        let name = tank.contents().map(|(fluid, _)| self.fluid_text(fluid));
        let amount = tank.contents().map_or(0, |(_, n)| n.into());
        vec![tank_line(name, amount, tank.capacity().into())]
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

/// 储罐那一行：空罐只写容量。
fn tank_line(name: Option<String>, amount: u64, cap: u64) -> LookLine {
    let cap_s = cap.to_string();
    let text = match name {
        Some(name) => crate::i18n::tr_args(
            "play.factory.tank_amount",
            &[
                ("name", &name),
                ("amount", &amount.to_string()),
                ("cap", &cap_s),
            ],
        ),
        None => crate::i18n::tr_args("play.factory.tank_empty", &[("cap", &cap_s)]),
    };
    LookLine::brief(text)
}
