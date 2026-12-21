//! 预演结果：各机器此刻在干什么、箱子与机器里一共有多少东西。

use crate::sim::Rehearsal;
use mw_factory_host::{SourceSlot, WindowState};
use mw_items::ItemId;
use mw_machine::ResidentKind;
use mw_world::{BlockPos, BlockRegistry, LocalPos};
use std::collections::BTreeMap;

/// 一台机器或发电机。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineRow {
    /// 坐标。
    pub pos: [i32; 3],
    /// 方块名。
    pub block: String,
    /// 状态大类。
    pub state: WindowState,
    /// 原因编码，同机器窗口。
    pub reason: u8,
    /// 原因涉及的物品键。
    pub reason_item: String,
    /// 可选的配方编号与产出的物品键。
    pub recipes: Vec<(u32, String)>,
}

/// 某一时刻的工厂概况。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// 相对快照过去的游戏毫秒。
    pub elapsed_ms: u64,
    /// 机器，按坐标排序。
    pub machines: Vec<MachineRow>,
    /// 箱子与机器槽里的物品合计（不含管道在途）。
    pub totals: BTreeMap<String, u64>,
    /// 上面出现过的物品键与方块名（去掉 `base:`）对应的显示名。
    pub names: BTreeMap<String, String>,
    /// 设有模块的调度节点与请求桌的现有设置。
    pub routes: Vec<([i32; 3], Vec<String>)>,
}

impl Rehearsal {
    /// 读当前概况。
    pub fn report(&self) -> Report {
        let factory = &self.state.industry.shop.factory;
        let mut cells: Vec<BlockPos> = factory
            .resident_cells()
            .filter(|(_, k)| !matches!(k, ResidentKind::Cable))
            .map(|(p, _)| p)
            .collect();
        cells.sort();
        cells.dedup();
        let mut totals = BTreeMap::new();
        let mut machines = Vec::new();
        for pos in cells {
            let Some(w) = self.state.machine_window(pos, 0) else {
                continue;
            };
            for (key, n) in w.inputs.iter().chain(&w.outputs) {
                *totals.entry(key.clone()).or_insert(0) += u64::from(*n);
            }
            let block = self.world.chunk(pos.chunk()).and_then(|c| {
                let l: LocalPos = pos.local();
                self.registry.def(c.get(l)).map(|d| d.name.clone())
            });
            machines.push(MachineRow {
                pos: [pos.x, pos.y, pos.z],
                block: block.unwrap_or_default(),
                state: w.state,
                reason: w.reason,
                reason_item: w.reason_item,
                recipes: w
                    .recipes
                    .iter()
                    .filter_map(|r| Some((r.id, r.outputs.first()?.0.clone())))
                    .collect(),
            });
        }
        let items = self.state.industry.items();
        let mut routes = Vec::new();
        for chest in self.chests.0.values() {
            for slot in chest.slots.iter().flatten() {
                if let SourceSlot::Plain(id, n) = *slot {
                    if (id as usize) < items.len() {
                        *totals.entry(items.get(ItemId(id)).key.clone()).or_insert(0) +=
                            u64::from(n);
                    }
                }
            }
        }
        for pos in self.route_cells() {
            routes.push(([pos.x, pos.y, pos.z], self.state.industry.config_of(pos)));
        }
        let mut names = BTreeMap::new();
        let shown = totals
            .keys()
            .map(String::as_str)
            .chain(machines.iter().flat_map(|m| {
                [m.block.trim_start_matches("base:"), m.reason_item.as_str()]
                    .into_iter()
                    .chain(m.recipes.iter().map(|r| r.1.as_str()))
            }));
        for key in shown {
            if let Some(id) = items.id(key) {
                names.insert(key.to_owned(), items.get(id).name.clone());
            }
        }
        Report {
            names,
            elapsed_ms: self.state.industry.now_ms().saturating_sub(self.start_ms),
            machines,
            totals,
            routes,
        }
    }

    /// 快照里的调度节点与请求桌。
    fn route_cells(&self) -> Vec<BlockPos> {
        let mut out = Vec::new();
        for c in self.world.loaded() {
            let Some(chunk) = self.world.chunk(c) else {
                continue;
            };
            if !chunk.palette().iter().any(|&id| {
                self.registry
                    .def(id)
                    .is_some_and(|d| d.name.contains("route") || d.name.contains("desk"))
            }) {
                continue;
            }
            for l in crate::capture::cells() {
                let pos = BlockPos::new(
                    c.x * mw_world::CHUNK_SIZE + i32::from(l.x),
                    c.y * mw_world::CHUNK_SIZE + i32::from(l.y),
                    c.z * mw_world::CHUNK_SIZE + i32::from(l.z),
                );
                if self.state.industry.pipes().is_route(pos) {
                    out.push(pos);
                }
            }
        }
        out.sort();
        out
    }
}
