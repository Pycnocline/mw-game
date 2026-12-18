//! 世界里的库网：方块摆放、盘架里的盘和存档。
//!
//! 本模块只连接世界和 `mw-vault-site`。终端界面、取放物品的操作各有自己的层，
//! 通过 [`VaultNet`] 的几个小接口交换数据。

use crate::saving::Saving;
use mw_items::ItemRegistry;
use mw_save::{load_all, save_all, Persist, StateStore};
use mw_vault::access::Perm;
use mw_vault::channels::Verdict;
use mw_vault::media::{Medium, Store};
use mw_vault::terminal::{Denied, Entry, Terminal};
use mw_vault::vault::Vault;
use mw_vault::Key;
use mw_vault_site::{Racks, Site};
use mw_world::{BlockPos, BlockRegistry, World, WorldEvent};

/// 盘架状态在存档里的域名。
const RACKS_DOMAIN: &str = "vault-racks";

pub struct VaultNet {
    site: Site,
    racks: Racks,
    /// 拆盘架得到、背包暂时放不下的盘，下一帧再给玩家。
    pub(crate) pending: Vec<mw_items::ItemStack>,
}

struct RacksSave<'a> {
    racks: &'a mut Racks,
    items: &'a ItemRegistry,
}

impl Persist for RacksSave<'_> {
    fn domain(&self) -> &'static str {
        RACKS_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let items = self.items;
        self.racks.save(&|k: Key| {
            ((k as usize) < items.len()).then(|| items.get(mw_items::ItemId(k)).key.clone())
        })
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let items = self.items;
        let dropped = self
            .racks
            .load(bytes, &|n: &str| items.id(n).map(|i| i.0))?;
        if dropped > 0 {
            eprintln!("库网存档里有 {dropped} 项物品当前不存在，已丢弃");
        }
        Ok(())
    }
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

impl VaultNet {
    /// 建库网状态，有存档时读回盘架。读不出的域只提示，不中断开局。
    pub fn open(blocks: &dyn BlockRegistry, saving: Option<&Saving>, items: &ItemRegistry) -> Self {
        let mut vault = Self::new(blocks);
        if let Some(s) = saving {
            for problem in s.with_store(|store| vault.load_state(store, items)) {
                eprintln!("存档里的库网状态读不出：{problem}");
            }
        }
        vault
    }

    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            site: Site::new(blocks),
            racks: Racks::new(),
            pending: Vec::new(),
        }
    }

    /// 世界事件入账。盘架被拆后，盘经 [`VaultNet::reap`] 带着内容回到玩家手里。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        self.site.apply(world, events);
    }

    /// 这个位置是不是库网终端。
    pub fn is_terminal(&self, pos: BlockPos) -> bool {
        use mw_vault::channels::DeviceKind;
        use mw_vault_site::Role;
        matches!(
            self.site.role_at(pos),
            Some(Role::Device(DeviceKind::Terminal))
        )
    }

    pub fn site(&self) -> &Site {
        &self.site
    }

    pub fn racks(&mut self) -> &mut Racks {
        &mut self.racks
    }

    /// 一台设备当前的通道结果。
    pub fn verdict(&self, pos: BlockPos) -> Option<Verdict> {
        self.site.verdicts().remove(&pos)
    }

    /// 在终端所在网络的合并库上做一件事，改动写回盘架。终端不在线返回 `None`。
    fn with_net<R>(&mut self, term: BlockPos, f: impl FnOnce(&mut Vault) -> R) -> Option<R> {
        let racks = self.site.racks_for(term);
        if racks.is_empty() {
            return None;
        }
        let mut vault = self.racks.assemble(&racks);
        let out = f(&mut vault);
        self.racks.write_back(&racks, &vault);
        Some(out)
    }

    /// 终端上看到的条目。单人游戏里操作者拥有全部权限，权限表接入后在这里传入。
    pub fn entries(
        &mut self,
        term: BlockPos,
        view: &Terminal,
        items: &ItemRegistry,
    ) -> Option<Vec<Entry>> {
        self.with_net(term, |v| {
            let name = |m: Medium, k: Key| match m {
                Medium::Item if (k as usize) < items.len() => {
                    items.get(mw_items::ItemId(k)).name.clone()
                }
                _ => format!("#{k}"),
            };
            view.entries(v, Perm::ALL, &name, &|_, _| false)
        })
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

    pub fn save_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let save = RacksSave {
            racks: &mut self.racks,
            items,
        };
        save_all(store, &[&save])
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    pub fn load_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let mut save = RacksSave {
            racks: &mut self.racks,
            items,
        };
        load_all(store, &mut [&mut save])
    }
}
