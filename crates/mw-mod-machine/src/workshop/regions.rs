//! 按区域推进：货运交接时刻切开时间段，并给增量镜像共用线程预算。

use super::{Pages, Workshop};

impl Workshop {
    /// 在同一个线程预算中读取全量快照或更新增量镜像。
    pub fn production_pages(
        pool: Option<&mw_runtime::SimPool>,
    ) -> impl mw_power::PageExecutor + '_ {
        Pages(pool.map_or_else(mw_runtime::Par::serial, mw_runtime::SimPool::par))
    }

    /// 在货运交接时刻切开推进，交接后立即唤醒可能缺料或堵塞的普通事件路径。
    pub fn advance_regions(
        &mut self,
        ms: u64,
        pool: Option<&mw_runtime::SimPool>,
        freight: &mut mw_machine::RegionalFreight,
    ) -> Result<(), &'static str> {
        let target = self.now_ms().checked_add(ms).ok_or("游戏时钟溢出")?;
        while let Some(next) = freight.next_ms().filter(|&t| t <= target) {
            self.advance_scheduled(
                next.checked_sub(self.now_ms()).ok_or("遗漏货运交接")?,
                pool,
                |_| {},
            )?;
            freight.exchange(&mut self.factory.plant)?;
            if self.factory.plant.district_stats().is_none() {
                self.advance_scheduled(0, pool, |_| {})?;
            }
            if next == target {
                return Ok(());
            }
        }
        self.advance_scheduled(target - self.now_ms(), pool, |_| {})
    }
}
