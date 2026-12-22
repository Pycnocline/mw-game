//! 导入口和导出口：库网与紧挨着的箱子、熔炉、漏斗之间的自动搬运。
//!
//! 导入口把邻格容器里的物品收进网络（熔炉只收输出槽）。导出口只送指定的那一种物品：
//! 手持物品右键指定，再用同一种右键取消。容器的认法、熔炉进哪个槽和容器锁都沿用漏斗的规则。
//! 按游戏时间每 [`PORT_PERIOD_MS`] 毫秒一拍，一个口一拍最多搬 [`PORT_BATCH`] 件（暂定值）。
//! 带耐久或附加数据的物品不搬，网络只按种类记数。液体部分见 `fluid_ports`。

use crate::fluid_ports::Tanked;
use crate::VaultNet;
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_mod_containers::hopper::{port, room, HopperWorld, Port};
use mw_mod_containers::{fuel_burn_ms, FURNACE_OUTPUT_SLOT};
use mw_save::{Reader, Writer};
use mw_vault::channels::DeviceKind;
use mw_vault::media::Medium;
use mw_vault_site::Role;
use mw_world::{BlockPos, WorldEvent};
use std::collections::BTreeMap;

/// 两次搬运之间的游戏毫秒数。
pub const PORT_PERIOD_MS: u64 = 500;
/// 一个口一拍最多搬的件数。
pub const PORT_BATCH: u32 = 4;
/// 一次调用最多补跑的拍数，停顿更久的部分不补。
const MAX_CATCH_UP: u64 = 20;
const VERSION: u8 = 2;
const IMPORT: &str = "base:vault_port_in";
pub(crate) const EXPORT: &str = "base:vault_port_out";
pub(crate) const SIDES: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [-1, 0, 0],
    [1, 0, 0],
    [0, 0, -1],
    [0, 0, 1],
];

/// 右键导入口或导出口的结果，界面据此给提示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortUse {
    /// 这一格不是导入口也不是导出口。
    Nothing,
    /// 导入口没有设置。
    Import,
    /// 导出口指定了这种物品。
    Set(ItemId),
    /// 导出口取消了指定。
    Cleared,
    /// 空手查看导出口当前指定的物品。
    Shows(Option<ItemId>),
    /// 库存信号口现在看的东西：物品、满强度件数、当前强度。
    Signal(Option<(ItemId, u32, u8)>),
}

#[derive(Default)]
pub(crate) struct Ports {
    /// 导出口指定的物品。
    filters: BTreeMap<BlockPos, ItemId>,
    /// 导出口指定的液体编号。
    pub(crate) fluids: BTreeMap<BlockPos, u32>,
    carry_ms: u64,
    /// 网络里的接口位置，按拓扑版本缓存。
    at: (u64, Vec<BlockPos>),
}

impl Ports {
    /// 走过 `dt_ms` 后该跑的拍数。
    pub(crate) fn beats(&mut self, dt_ms: u64) -> u64 {
        self.carry_ms += dt_ms;
        let beats = self.carry_ms / PORT_PERIOD_MS;
        self.carry_ms %= PORT_PERIOD_MS;
        beats.min(MAX_CATCH_UP)
    }

    /// 方块换掉后丢掉它的设置。
    pub(crate) fn forget(&mut self, events: &[WorldEvent]) {
        for event in events {
            if let WorldEvent::BlockChanged { pos, .. } = *event {
                self.filters.remove(&pos);
                self.fluids.remove(&pos);
            }
        }
    }

    pub(crate) fn save(&self, items: &ItemRegistry) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION);
        w.u32(self.filters.len() as u32);
        for (pos, &item) in &self.filters {
            w.pos(*pos).str(&items.get(item).key);
        }
        w.u32(self.fluids.len() as u32);
        for (pos, &fluid) in &self.fluids {
            w.pos(*pos).u32(fluid);
        }
        w.finish()
    }

    pub(crate) fn load(bytes: &[u8], items: &ItemRegistry) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("导出口存档版本不认识".into());
        }
        let mut out = Self::default();
        for _ in 0..r.u32()? {
            let pos = r.pos()?;
            let key = std::str::from_utf8(r.bytes()?).map_err(|e| e.to_string())?;
            // 物品表里已经没有的指定直接丢掉。
            if let Some(item) = items.id(key) {
                out.filters.insert(pos, item);
            }
        }
        for _ in 0..r.u32()? {
            let pos = r.pos()?;
            out.fluids.insert(pos, r.u32()?);
        }
        Ok(out)
    }
}

impl VaultNet {
    /// `pos` 处的导出口现在指定的物品。
    pub fn port_item(&self, pos: BlockPos) -> Option<ItemId> {
        self.ports.filters.get(&pos).copied()
    }

    /// 右键 `pos`。`name` 是该格方块名，`held` 是手上的物品种类。
    pub fn use_port(&mut self, pos: BlockPos, name: &str, held: Option<ItemId>) -> PortUse {
        match name {
            IMPORT => PortUse::Import,
            crate::signal_port::SIGNAL_BLOCK => self.use_signal(pos, held),
            EXPORT => match held {
                None => PortUse::Shows(self.ports.filters.get(&pos).copied()),
                Some(item) if self.ports.filters.get(&pos) == Some(&item) => {
                    self.ports.filters.remove(&pos);
                    PortUse::Cleared
                }
                Some(item) => {
                    self.ports.filters.insert(pos, item);
                    PortUse::Set(item)
                }
            },
            _ => PortUse::Nothing,
        }
    }

    /// 记下的摆放里 `pos` 是不是库网接口。联机命令用它认导出口。
    pub(crate) fn is_port(&mut self, pos: BlockPos) -> bool {
        self.port_positions().contains(&pos)
    }

    /// 导入导出口按游戏时间走 `dt_ms`，返回是否搬动过东西。
    pub fn tick_ports(
        &mut self,
        world: &mut dyn HopperWorld,
        items: &ItemRegistry,
        dt_ms: u64,
        mut tanks: Option<Tanked<'_>>,
    ) -> bool {
        let beats = self.ports.beats(dt_ms);
        if beats == 0 {
            return false;
        }
        self.sample_signals(world, items);
        let at = self.port_positions();
        let mut moved = false;
        for _ in 0..beats {
            for &pos in &at {
                let here = [pos.x, pos.y, pos.z];
                match world.block_name(here) {
                    Some(IMPORT) => {
                        moved |= self.import(pos, world, items);
                        if let Some(t) = tanks.as_mut() {
                            moved |= self.import_fluid(pos, &|a, b| world.allows(a, b), t);
                        }
                    }
                    Some(EXPORT) => {
                        moved |= self.export(pos, world, items);
                        if let Some(t) = tanks.as_mut() {
                            moved |= self.export_fluid(pos, &|a, b| world.allows(a, b), t);
                        }
                    }
                    _ => {}
                }
            }
        }
        moved
    }

    /// 网络里全部导入导出口的位置。
    pub fn port_positions(&mut self) -> Vec<BlockPos> {
        let site = self.network.site();
        if self.ports.at.0 != site.revision() {
            let at = site
                .placed()
                .filter(|&(_, role)| role == Role::Device(DeviceKind::ExtPort))
                .map(|(pos, _)| pos)
                .collect();
            self.ports.at = (site.revision(), at);
        }
        self.ports.at.1.clone()
    }

    fn import(&mut self, pos: BlockPos, world: &mut dyn HopperWorld, items: &ItemRegistry) -> bool {
        let here = [pos.x, pos.y, pos.z];
        let mut left = PORT_BATCH;
        for side in SIDES {
            if left == 0 {
                break;
            }
            let near = [here[0] + side[0], here[1] + side[1], here[2] + side[2]];
            let Some(kind) = world.block_name(near).and_then(port) else {
                continue;
            };
            if !world.allows(here, near) {
                continue;
            }
            let Some(mut slots) = world.slots(near) else {
                continue;
            };
            let Some(mut stock) = self.network.stock(pos) else {
                return false;
            };
            let mut changed = false;
            for (i, slot) in slots.iter_mut().enumerate() {
                let Some(stack) = *slot else { continue };
                let output_only = kind == Port::Furnace && i != FURNACE_OUTPUT_SLOT as usize;
                if output_only || left == 0 || !plain(&stack, items) {
                    continue;
                }
                let want = stack.count.min(left);
                let rest = mw_vault::vault::Stock::insert(
                    &mut stock,
                    Medium::Item,
                    stack.item.0,
                    u64::from(want),
                )
                .rest;
                let taken = want - rest as u32;
                if taken > 0 {
                    left -= taken;
                    changed = true;
                    *slot = (stack.count > taken).then(|| stack.with_count(stack.count - taken));
                }
            }
            if changed {
                world.set_slots(near, slots);
            }
        }
        left < PORT_BATCH
    }

    fn export(&mut self, pos: BlockPos, world: &mut dyn HopperWorld, items: &ItemRegistry) -> bool {
        let Some(&item) = self.ports.filters.get(&pos) else {
            return false;
        };
        let here = [pos.x, pos.y, pos.z];
        let one = ItemStack::new(item, 1);
        // 燃料进熔炉的燃料槽，其余进原料槽。
        let into_top = fuel_burn_ms(&items.get(item).key).is_none();
        let key = item.0;
        let mut left = PORT_BATCH;
        for side in SIDES {
            let near = [here[0] + side[0], here[1] + side[1], here[2] + side[2]];
            let Some(kind) = world.block_name(near).and_then(port) else {
                continue;
            };
            if !world.allows(here, near) {
                continue;
            }
            let Some(mut slots) = world.slots(near) else {
                continue;
            };
            let mut changed = false;
            while left > 0 {
                let Some(j) = room(&slots, kind, into_top, &one, items) else {
                    break;
                };
                let Some(Ok(1)) = self.network.take(pos, Medium::Item, key, 1, 1) else {
                    break;
                };
                let count = slots[j].map_or(0, |s| s.count) + 1;
                slots[j] = Some(one.with_count(count));
                left -= 1;
                changed = true;
            }
            if changed {
                world.set_slots(near, slots);
            }
        }
        left < PORT_BATCH
    }
}

/// 只有不带耐久和附加数据的物品能按种类记数。
pub(crate) fn plain(stack: &ItemStack, items: &ItemRegistry) -> bool {
    stack.data.is_none() && items.max_stack(stack.item) > 1
}
