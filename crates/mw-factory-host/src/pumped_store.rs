//! 抽水蓄能的存档域与读数。

use crate::FactoryState;
use mw_mod_storage::PumpedReadout;
use mw_save::StateStore;
use mw_world::BlockPos;

/// 抽水蓄能站的状态域；没有它按没有蓄能站读入。
const PUMPED: &str = "workshop_pumped";

impl FactoryState {
    /// 某位置的蓄能站读数（控制器或已入网机组）。
    pub fn pumped_at(&self, pos: BlockPos) -> Option<PumpedReadout> {
        self.pumped.readout(&self.industry.shop.factory, pos)
    }

    pub(crate) fn load_pumped(&mut self, store: &mut dyn StateStore) {
        match store.read_state(PUMPED) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.pumped.load(&bytes) {
                    eprintln!("存档里的抽水蓄能状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的抽水蓄能状态读取失败，已跳过：{e}"),
        }
    }

    pub(crate) fn save_pumped(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let bytes = self.pumped.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(PUMPED, &bytes) {
            failed.push(format!("{PUMPED}：{e}"));
        }
    }
}
