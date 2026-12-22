//! 库存信号口：按指定物品在库网里的存量，往挨着的信号线上送强度。
//!
//! 手持物品右键指定看哪种，同一种再点换满强度要的件数，轮完一圈取消。强度是
//! 存量与件数的比例换算到 0–15，有货至少为 1，满了才是 15。存量算盘和外接口外面的箱子。
//! 随导入导出口一起按游戏时间取样；接线由宿主用 [`VaultNet::signal_outputs`] 写进电路。

use crate::{PortUse, RemotePage, VaultNet};
use mw_items::{ItemId, ItemRegistry};
use mw_mod_containers::hopper::HopperWorld;
use mw_save::{Reader, StateStore, Writer};
use mw_vault::channels::DeviceKind;
use mw_vault_site::Role;
use mw_world::{BlockPos, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 库存信号口的方块名。
pub const SIGNAL_BLOCK: &str = "base:vault_port_signal";
/// 右键轮换的满强度件数。
const TARGETS: [u32; 5] = [64, 256, 1024, 4096, 16];
const VERSION: u8 = 1;
const DOMAIN: &str = "vault-signal";

#[derive(Clone, Copy)]
struct Watch {
    item: ItemId,
    target: u32,
    level: u8,
}

#[derive(Default)]
pub(crate) struct Signals {
    watches: BTreeMap<BlockPos, Watch>,
    /// 拆掉的口，电路里的端口要撤掉。
    gone: BTreeSet<BlockPos>,
    /// 网络里的信号口位置，按拓扑版本缓存。
    at: (u64, Vec<BlockPos>),
}

impl Signals {
    pub(crate) fn forget(&mut self, events: &[WorldEvent]) {
        for event in events {
            if let WorldEvent::BlockChanged { pos, .. } = *event {
                self.watches.remove(&pos);
                if self.at.1.contains(&pos) {
                    self.gone.insert(pos);
                }
            }
        }
    }

    pub(crate) fn save(&self, items: &ItemRegistry) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(VERSION);
        w.u32(self.watches.len() as u32);
        for (pos, watch) in &self.watches {
            w.pos(*pos).str(&items.get(watch.item).key);
            w.u32(watch.target).u8(watch.level);
        }
        w.finish()
    }

    pub(crate) fn load(bytes: &[u8], items: &ItemRegistry) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != VERSION {
            return Err("信号口存档版本不认识".into());
        }
        let mut out = Self::default();
        for _ in 0..r.u32()? {
            let pos = r.pos()?;
            let key = std::str::from_utf8(r.bytes()?).map_err(|e| e.to_string())?;
            let (target, level) = (r.u32()?, r.u8()?);
            if let Some(item) = items.id(key) {
                let watch = Watch {
                    item,
                    target: target.max(1),
                    level,
                };
                out.watches.insert(pos, watch);
            }
        }
        Ok(out)
    }
}

/// 存量换算成强度。
fn strength(count: u64, target: u32) -> u8 {
    if count == 0 {
        return 0;
    }
    (count.saturating_mul(15) / u64::from(target.max(1))).clamp(1, 15) as u8
}

impl VaultNet {
    pub(crate) fn save_signals(
        &self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
        failed: &mut Vec<String>,
    ) {
        if let Err(e) = store.write_state(DOMAIN, &self.signals.save(items)) {
            failed.push(format!("{DOMAIN}：{e}"));
        }
    }

    pub(crate) fn load_signals(
        &mut self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
        failed: &mut Vec<String>,
    ) {
        let read = store.read_state(DOMAIN).map_err(|e| e.to_string());
        let loaded = read.and_then(|b| b.map(|b| Signals::load(&b, items)).transpose());
        match loaded {
            Ok(Some(signals)) => self.signals = signals,
            Ok(None) => {}
            Err(e) => failed.push(format!("{DOMAIN}：{e}")),
        }
    }

    /// `pos` 处是不是网络里记着的信号口。
    pub(crate) fn is_signal(&self, pos: BlockPos) -> bool {
        matches!(
            self.site().role_at(pos),
            Some(Role::Device(DeviceKind::Signal))
        )
    }

    /// `pos` 处的信号口在看什么：物品、满强度件数、当前强度。
    pub fn signal_watch(&self, pos: BlockPos) -> Option<(ItemId, u32, u8)> {
        let w = self.signals.watches.get(&pos)?;
        Some((w.item, w.target, w.level))
    }

    /// 右键信号口：空手看现状，拿着东西指定。
    pub(crate) fn use_signal(&mut self, pos: BlockPos, held: Option<ItemId>) -> PortUse {
        PortUse::Signal(match held {
            None => self.signal_watch(pos),
            Some(item) => self.set_signal(pos, item),
        })
    }

    /// 手持 `item` 右键信号口：换种类，或换件数，轮完取消。返回之后看的东西。
    pub fn set_signal(&mut self, pos: BlockPos, item: ItemId) -> Option<(ItemId, u32, u8)> {
        let next = match self.signals.watches.get(&pos) {
            Some(w) if w.item == item => {
                let i = TARGETS.iter().position(|&t| t == w.target);
                i.and_then(|i| TARGETS.get(i + 1).copied())
            }
            _ => Some(TARGETS[0]),
        };
        match next {
            Some(target) => {
                let level = strength(self.disk_total(pos, item.0), target);
                let watch = Watch {
                    item,
                    target,
                    level,
                };
                self.signals.watches.insert(pos, watch);
            }
            None => {
                self.signals.watches.remove(&pos);
            }
        }
        self.signal_watch(pos)
    }

    /// 联机右键信号口时发给客户端的现状。
    pub(crate) fn signal_page(&self, pos: BlockPos, items: &ItemRegistry) -> RemotePage {
        let watch = self.signal_watch(pos);
        RemotePage::Signal {
            item: watch.map_or_else(String::new, |w| items.get(w.0).key.clone()),
            target: watch.map_or(0, |w| w.1),
            level: watch.map_or(0, |w| u32::from(w.2)),
        }
    }

    /// 按此刻的库存重算每个口的强度。
    pub(crate) fn sample_signals(&mut self, world: &mut dyn HopperWorld, items: &ItemRegistry) {
        self.signal_positions();
        let watched: Vec<_> = self.signals.watches.iter().map(|(p, w)| (*p, *w)).collect();
        for (pos, watch) in watched {
            let boxes = self.external_boxes(pos, world);
            let outside = crate::box_stock(world, &boxes, items);
            let count = self.disk_total(pos, watch.item.0)
                + outside.get(&watch.item.0).copied().unwrap_or(0);
            if let Some(w) = self.signals.watches.get_mut(&pos) {
                w.level = strength(count, w.target);
            }
        }
    }

    /// 电路里该有的端口：`Some` 是这个口现在送的强度，`None` 是口拆掉了。
    pub fn signal_outputs(&self) -> impl Iterator<Item = (BlockPos, Option<u8>)> + '_ {
        let s = &self.signals;
        let gone = s.gone.iter().map(|&p| (p, None));
        let here = s.at.1.iter().map(|&p| {
            let level = s.watches.get(&p).map_or(0, |w| w.level);
            (p, Some(level))
        });
        gone.chain(here)
    }

    /// 网络里的信号口位置。
    fn signal_positions(&mut self) {
        let site = self.network.site();
        if self.signals.at.0 == site.revision() {
            return;
        }
        let at: Vec<BlockPos> = site
            .placed()
            .filter(|&(_, role)| role == Role::Device(DeviceKind::Signal))
            .map(|(pos, _)| pos)
            .collect();
        for p in &at {
            self.signals.gone.remove(p);
        }
        self.signals.at = (site.revision(), at);
    }
}

#[cfg(test)]
mod tests {
    use super::strength;

    #[test]
    fn levels_scale_with_stock() {
        assert_eq!(strength(0, 64), 0);
        assert_eq!(strength(1, 4096), 1);
        assert_eq!(strength(32, 64), 7);
        assert_eq!(strength(63, 64), 14);
        assert_eq!(strength(640, 64), 15);
    }
}
