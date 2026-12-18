//! 工业状态的存档：机器库存与批次、发电机燃料、储能电量，按方块位置存进 `mw-save`。
//!
//! 物品按名称（`items.json` 里的键）存，换了物品表也不会错位。读档时先把状态
//! 停放在工厂里，区块流入、机器方块出现的那一刻再取走，所以读档不必等世界加载完。

use crate::industry::Industry;
use crate::wells;
use mw_items::{ItemId as Item, ItemRegistry};
use mw_machine::{ItemId, ItemNames, MachinesSave, PowerSave};
use mw_save::{load_all, save_all, StateStore};

struct Names<'a>(&'a ItemRegistry);

impl ItemNames for Names<'_> {
    fn name(&self, id: ItemId) -> Option<String> {
        ((id as usize) < self.0.len()).then(|| self.0.get(Item(id)).key.clone())
    }

    fn id(&self, name: &str) -> Option<ItemId> {
        self.0.id(name).map(|i| i.0)
    }
}

impl Industry {
    /// 把机器和电力方块的状态写进存储。返回没写成的域和原因，供界面提示。
    pub fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let names = Names(&self.items);
        let machines = MachinesSave {
            factory: &mut self.factory,
            names: &names,
        };
        // 两个域各借一次工厂：先存机器，再存电力。
        let mut failed = save_all(store, &[&machines]);
        let power = PowerSave {
            factory: &mut self.factory,
        };
        failed.extend(save_all(store, &[&power]));
        if let Some(w) = &self.wells {
            let bytes = w.write().unwrap_or_else(|e| e.into_inner()).save();
            if let Err(e) = store.write_state(wells::DOMAIN, &bytes) {
                failed.push((wells::DOMAIN.to_string(), e));
            }
        }
        failed
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    /// 从存储还原。没存过的域保持原样；读不出的域记在返回值里，工厂不受影响。
    pub fn load_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let names = Names(&self.items);
        let mut machines = MachinesSave {
            factory: &mut self.factory,
            names: &names,
        };
        let mut problems = load_all(store, &mut [&mut machines]);
        let mut power = PowerSave {
            factory: &mut self.factory,
        };
        problems.extend(load_all(store, &mut [&mut power]));
        if let Some(w) = &self.wells {
            match store.read_state(wells::DOMAIN) {
                Ok(Some(bytes)) => {
                    if let Err(e) = w.write().unwrap_or_else(|e| e.into_inner()).load(&bytes) {
                        problems.push(format!("{}：{e}", wells::DOMAIN));
                    }
                }
                Ok(None) => {}
                Err(e) => problems.push(format!("{}：{e}", wells::DOMAIN)),
            }
        }
        problems
    }
}
