//! 有断电记录仪或计量表时，把工厂推进按游戏时间切片并采样；都没有时原样一步走完。
//!
//! 记录仪在整秒边界（`…000`）采样，计量表在整秒的最后一毫秒（`…999`）采样。

use crate::FactoryState;

impl FactoryState {
    /// 用 `step` 走完 `dt_ms` 毫秒；切片后结果与调用方给的步长无关。
    pub(crate) fn sliced(
        &mut self,
        dt_ms: u64,
        mut step: impl FnMut(&mut Self, u64) -> Result<(), String>,
    ) -> Result<(), String> {
        let outage = self.outage.is_active();
        let meters = self.meter_log.is_active(&self.industry.shop.factory);
        if !outage && !meters {
            return step(self, dt_ms);
        }
        let mut now = self.industry.now_ms();
        let target = now.saturating_add(dt_ms);
        loop {
            let second = now / 1000 * 1000;
            let boundary = second.saturating_add(1000);
            let last = second.saturating_add(999);
            let stop = if meters && now < last { last } else { boundary };
            let to = stop.min(target);
            step(self, to - now)?;
            if to > now {
                if meters && to % 1000 == 999 {
                    self.meter_log.sample(&self.industry.shop.factory);
                }
                if outage && to == boundary {
                    self.outage.sample(&self.industry.shop.factory, to);
                }
            }
            if to >= target {
                return Ok(());
            }
            now = to;
        }
    }
}
