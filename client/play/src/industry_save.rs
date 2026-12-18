//! 工业状态的存档：机器库存与批次、发电机燃料、储能电量，按方块位置存进 `mw-save`。
//!
//! 物品按名称（`items.json` 里的键）存，换了物品表也不会错位。读档时先把状态
//! 停放在工厂里，区块流入、机器方块出现的那一刻再取走，所以读档不必等世界加载完。

use crate::industry::Industry;
use crate::wells;
use mw_save::StateStore;

impl Industry {
    /// 保存加工、供电与井口。
    pub fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.shop.save_blocks(store);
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
        let mut problems = self.shop.load_blocks(store);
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
