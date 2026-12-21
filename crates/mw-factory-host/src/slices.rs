//! 有断电记录仪时，把工厂推进按游戏整秒切片并在每个边界采样；没有时原样一步走完。

use crate::FactoryState;

impl FactoryState {
    /// 用 `step` 走完 `dt_ms` 毫秒；切片后结果与调用方给的步长无关。
    pub(crate) fn sliced(
        &mut self,
        dt_ms: u64,
        mut step: impl FnMut(&mut Self, u64) -> Result<(), String>,
    ) -> Result<(), String> {
        if !self.outage.is_active() {
            return step(self, dt_ms);
        }
        let mut now = self.industry.now_ms();
        let target = now.saturating_add(dt_ms);
        loop {
            let boundary = (now / 1000).saturating_add(1).saturating_mul(1000);
            let to = boundary.min(target);
            step(self, to - now)?;
            if to == boundary && to > now {
                self.outage.sample(&self.industry.shop.factory, to);
            }
            if to >= target {
                return Ok(());
            }
            now = to;
        }
    }
}
