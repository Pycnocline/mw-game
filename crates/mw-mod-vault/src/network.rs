//! 世界事件、通道和盘架统一通过库网状态结算，桌面与底座避免各算一次。

use mw_vault::access::Perm;
use mw_vault::channels::{DeviceKind, Verdict};
use mw_vault::media::{Medium, Store};
use mw_vault::terminal::{Denied, Entry, Terminal};
use mw_vault::vault::Vault;
use mw_vault::Key;
use mw_vault_site::{Racks, Role, Site};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeSet;

/// 一份库网布局和所有盘位，物品编号由装配方映射到稳定名称。
pub struct Network {
    pub(crate) site: Site,
    pub(crate) racks: Racks,
}

/// 存储盘物品对应的盘：`vault_disk_N` 是物品盘，`vault_disk_fluid_N` 是流体盘，N 为 1 至 4。
pub fn disk_for(item_key: &str) -> Option<Store> {
    let name = item_key.strip_prefix("vault_disk_")?;
    let (medium, tier) = match name.strip_prefix("fluid_") {
        Some(t) => (Medium::Fluid, t),
        None => (Medium::Item, name),
    };
    Store::disk(medium, tier.parse().ok()?)
}

impl Network {
    /// 从方块表解析库网角色。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            site: Site::new(blocks),
            racks: Racks::new(),
        }
    }

    /// 世界事件入账。盘架被拆后，由宿主把盘连同其内容返给玩家。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        self.site.apply(world, events);
    }

    /// 这个位置是不是库网终端。
    pub fn is_terminal(&self, pos: BlockPos) -> bool {
        matches!(
            self.site.role_at(pos),
            Some(Role::Device(DeviceKind::Terminal))
        )
    }

    /// 当前布局，用于显示通道和设备诊断。
    pub fn site(&self) -> &Site {
        &self.site
    }

    /// 要装卸或存档的盘架。
    pub fn racks(&mut self) -> &mut Racks {
        &mut self.racks
    }

    /// 一台设备当前的通道结果。
    pub fn verdict(&self, pos: BlockPos) -> Option<Verdict> {
        self.site.verdicts().remove(&pos)
    }

    /// 在终端所在网络的合并库上做一件事，改动写回盘架。终端不在线返回 `None`。
    fn with_net<R>(&mut self, term: BlockPos, f: impl FnOnce(&mut Vault) -> R) -> Option<R> {
        let racks = self.online(term)?;
        let mut vault = self.racks.assemble(&racks);
        let out = f(&mut vault);
        self.racks.write_back(&racks, &vault);
        Some(out)
    }

    /// 这个位置是否为盘架。
    pub fn is_rack(&self, pos: BlockPos) -> bool {
        matches!(self.site.role_at(pos), Some(Role::Device(DeviceKind::Rack)))
    }

    /// 读取在线盘架并按终端规则筛选。未联网时返回空值。
    pub fn entries(
        &self,
        term: BlockPos,
        view: &Terminal,
        name: &dyn Fn(Medium, Key) -> String,
    ) -> Option<Vec<Entry>> {
        let racks = self.online(term)?;
        let vault = self.racks.assemble(&racks);
        Some(view.entries(&vault, Perm::ALL, name, &|_, _| false))
    }

    pub(crate) fn online(&self, term: BlockPos) -> Option<Vec<BlockPos>> {
        let racks = self.site.racks_for(term);
        // 极远坐标压缩后可能得到同一个存储编号，避免把同一份盘内容写回两处。
        let mut seen = BTreeSet::new();
        if racks.is_empty() || !racks.iter().all(|p| seen.insert(Racks::store_id(*p, 0))) {
            return None;
        }
        Some(racks)
    }

    /// 从手上存入终端所在网络，返回存入量，装不下的留在手上。
    pub fn put(
        &mut self,
        term: BlockPos,
        medium: Medium,
        key: Key,
        n: u64,
    ) -> Option<Result<u64, Denied>> {
        self.with_net(term, |v| {
            Terminal::default().put(v, Perm::ALL, medium, key, n)
        })
    }

    /// 从网络取出至多 `n`，不超过 `limit`。
    pub fn take(
        &mut self,
        term: BlockPos,
        medium: Medium,
        key: Key,
        n: u64,
        limit: u64,
    ) -> Option<Result<u64, Denied>> {
        self.with_net(term, |v| {
            Terminal::default().take(v, Perm::ALL, medium, key, n, limit)
        })
    }
}
