//! 世界里的库网：方块摆放、盘架里的盘和存档。
//!
//! 本模块连接底座库网和玩家背包。终端界面、取放物品的操作各有自己的层，
//! 通过 [`VaultNet`] 的几个小接口交换数据。

use crate::saving::Saving;
use mw_items::ItemRegistry;
pub use mw_mod_vault::disk_for;
use mw_mod_vault::Network;
use mw_save::{load_all, save_all, Persist, StateStore};
use mw_vault::media::Medium;
use mw_vault::terminal::{Entry, Terminal};
use mw_vault::Key;
use mw_vault_site::Racks;
use mw_world::{BlockPos, BlockRegistry};

/// 盘架状态在存档里的域名。
const RACKS_DOMAIN: &str = "vault-racks";

pub struct VaultNet {
    network: Network,
    /// 拆盘架得到、背包暂时放不下的盘，下一帧再给玩家。
    pub(crate) pending: Vec<crate::vault_disks::Pending>,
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

impl std::ops::Deref for VaultNet {
    type Target = Network;

    fn deref(&self) -> &Network {
        &self.network
    }
}

impl std::ops::DerefMut for VaultNet {
    fn deref_mut(&mut self) -> &mut Network {
        &mut self.network
    }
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
            network: Network::new(blocks),
            pending: Vec::new(),
        }
    }

    /// 终端上看到的条目。单人游戏里操作者拥有全部权限，权限表接入后在这里传入。
    pub fn entries(
        &mut self,
        term: BlockPos,
        view: &Terminal,
        items: &ItemRegistry,
    ) -> Option<Vec<Entry>> {
        self.network.entries(term, view, &|m, k| match m {
            Medium::Item if (k as usize) < items.len() => {
                crate::i18n::item_def_name(items.get(mw_items::ItemId(k)))
            }
            _ => format!("#{k}"),
        })
    }

    pub fn save_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let save = RacksSave {
            racks: self.network.racks(),
            items,
        };
        let mut failed: Vec<_> = save_all(store, &[&save])
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect();
        if let Err(e) = self.save_pending(items, store) {
            failed.push(e);
        }
        failed
    }

    pub fn load_state(&mut self, store: &mut dyn StateStore, items: &ItemRegistry) -> Vec<String> {
        let mut save = RacksSave {
            racks: self.network.racks(),
            items,
        };
        let mut failed = load_all(store, &mut [&mut save]);
        if let Err(e) = self.load_pending(items, store) {
            failed.push(e);
        }
        failed
    }
}
