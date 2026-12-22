//! 世界事件、通道和盘架统一通过库网状态结算，桌面与底座避免各算一次。

use mw_vault::access::Perm;
use mw_vault::channels::{DeviceKind, Verdict};
use mw_vault::compute::Supply;
use mw_vault::media::{Medium, Store};
use mw_vault::terminal::{Denied, Entry, Terminal};
use mw_vault::Key;
use mw_vault_site::{NetStock, Racks, Role, Site};
use mw_world::{BlockPos, BlockRegistry, Face, World, WorldEvent};
use std::collections::BTreeMap;

/// 一份库网布局和所有盘位，物品编号由装配方映射到稳定名称。
pub struct Network {
    pub(crate) site: Site,
    pub(crate) racks: Racks,
    /// 盘架索引对应的摆放版本。
    synced: u64,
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
        Self::from_parts(Site::new(blocks), Racks::new())
    }

    pub(crate) fn from_parts(site: Site, racks: Racks) -> Self {
        Self {
            site,
            racks,
            synced: 0,
        }
    }

    /// 世界事件入账。盘架被拆后，由宿主把盘连同其内容返给玩家。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        self.site.apply(world, events);
        self.sync();
    }

    /// 摆放变过之后，对齐巨库容量和网络索引。
    fn sync(&mut self) {
        if self.synced != self.site.revision() {
            self.synced = self.site.revision();
            self.racks.sync_bulk(&self.site);
            self.racks.retarget(self.site.nets());
        }
    }

    /// 这个位置是不是库网终端。
    pub fn is_terminal(&self, pos: BlockPos) -> bool {
        matches!(
            self.site.role_at(pos),
            Some(Role::Device(DeviceKind::Terminal))
        )
    }

    /// 扳手断开或接回线缆的一面，见 [`Site::toggle_cut`]。
    pub fn toggle_cut(&mut self, pos: BlockPos, face: Face) -> Option<bool> {
        self.site.toggle_cut(pos, face)
    }

    /// 把断面变化写给世界，连接臂随之增减。
    pub fn sync_cuts(&mut self, world: &mut World) {
        self.site.sync_cuts(world);
    }

    /// 断面表的字节，供存档。
    pub fn save_cuts(&self) -> Vec<u8> {
        self.site.save_cuts()
    }

    /// 读回断面表，替换现有内容。
    pub fn load_cuts(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.site.load_cuts(bytes)
    }

    /// 换掉外部算力来源（通用机柜），见 [`Site::set_sources`]。
    pub fn set_sources(&mut self, sources: BTreeMap<BlockPos, (BlockPos, Supply)>) {
        self.site.set_sources(sources);
    }

    /// 当前布局，用于显示通道和设备诊断。
    pub fn site(&self) -> &Site {
        &self.site
    }

    /// 要装卸或存档的盘架。
    pub fn racks(&mut self) -> &mut Racks {
        &mut self.racks
    }

    /// 只读地看盘架里的盘。
    pub fn stored(&self) -> &Racks {
        &self.racks
    }

    /// 一台设备当前的通道结果。
    pub fn verdict(&self, pos: BlockPos) -> Option<Verdict> {
        self.site.verdicts().get(&pos).cloned()
    }

    /// 终端所在网络的合并库存，改动直接落在盘架里的盘上。终端不在线返回 `None`。
    pub fn stock(&mut self, term: BlockPos) -> Option<NetStock<'_>> {
        self.sync();
        self.racks.net(self.site.net_of(term)?)
    }

    /// 这个位置是否为盘架。
    pub fn is_rack(&self, pos: BlockPos) -> bool {
        matches!(self.site.role_at(pos), Some(Role::Device(DeviceKind::Rack)))
    }

    /// 读取在线盘架并按终端规则筛选。未联网时返回空值。
    pub fn entries(
        &mut self,
        term: BlockPos,
        view: &Terminal,
        name: &dyn Fn(Medium, Key) -> String,
    ) -> Option<Vec<Entry>> {
        let stock = self.stock(term)?;
        Some(view.entries(&stock, Perm::ALL, name, &|_, _| false))
    }

    /// 从手上存入终端所在网络，返回存入量，装不下的留在手上。
    pub fn put(
        &mut self,
        term: BlockPos,
        medium: Medium,
        key: Key,
        n: u64,
    ) -> Option<Result<u64, Denied>> {
        let mut stock = self.stock(term)?;
        Some(Terminal::default().put(&mut stock, Perm::ALL, medium, key, n))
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
        let mut stock = self.stock(term)?;
        Some(Terminal::default().take(&mut stock, Perm::ALL, medium, key, n, limit))
    }
}
