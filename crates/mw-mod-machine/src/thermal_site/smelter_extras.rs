//! 冶炼炉的耗材口、排放口与炉衬格（暂定，待设计）：耐火砖补进炉、炉衬限制目标炉温、烟尘进排放口。
//!
//! 耗材口里装耐火砖与炉衬物品。砖按炉里的备量补进炉（取走即归炉子，每块只在一处），炉子自己每 20 批
//! 扣一块；炉衬是目录里的物品不是方块，所以炉衬格就是耗材口里每种炉衬各一格，装上不消耗，
//! 最高一档的炉衬决定目标炉温上限。没装炉衬不设上限，没有耗材口的炉子照旧靠玩家命令送砖。
//! 排放口接每批的烟尘：放不下本批就不放行新批，没有排放口的炉子不产烟尘。
use super::smelter_io::Io;
use mw_content::shard_items::smelter_balance as bal;
use mw_machine::Furnace;

impl Io {
    /// 炉衬格给出的目标炉温上限（度）；没有耗材口、没装炉衬为 `None`。
    pub(super) fn liner_cap(&self) -> Option<u32> {
        self.ports.as_ref()?.liner_cap_deg(&self.kinds)
    }

    /// 放行批次时用的目标炉温：订单温度，不超过当前炉衬上限（炉衬被换低时按新上限）。
    pub(super) fn deg_now(&self) -> u32 {
        self.liner_cap().map_or(self.deg, |cap| self.deg.min(cap))
    }

    /// 排放口还放得下的烟尘件数；没有排放口为 `None`。
    pub(super) fn soot_free(&self) -> Option<u32> {
        self.ports.as_ref()?.soot_space(&self.kinds)
    }

    /// 把耗材口里的耐火砖补进炉，补到炉里备量为止。
    pub(super) fn feed_bricks(&self, furnace: &mut Furnace) {
        if let Some(ports) = &self.ports {
            let n = ports.feed_bricks(&self.kinds, furnace.bricks());
            if n > 0 {
                furnace.add_bricks(n);
            }
        }
    }

    /// 有排放口、可订批数却放不下下一批的烟尘，诊断显示 `ExhaustFull`。
    pub(super) fn waiting_exhaust(&self) -> bool {
        let need = self.held_soot + bal::SOOT_PER_BATCH * (self.queue.len() as u32 + 1);
        self.want > 0 && self.soot_free().is_some_and(|f| f < need)
    }
}
