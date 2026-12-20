//! tick 热点检测的宿主侧接线。关闭 `telemetry` 特性时所有方法为空操作。
//!
//! 检测关闭时，调度器每拍只读一次原子开关：不读时钟、不分配。计时仅用于诊断，
//! 不进入任何模拟状态，因此不影响确定性。

use crate::{BlockPos, RegionGrid, RegionId};

#[cfg(feature = "telemetry")]
mod on {
    use super::*;
    use mw_telemetry::hotspot::{Batch as Inner, Hotspots, RegionKey};
    use std::time::Instant;

    /// 本拍的检测状态。系统与站点实现通过 [`crate::Context::hot`] 读取。
    pub struct Hot {
        sink: Option<Hotspots>,
        detail: bool,
    }

    /// 一次计时。检测未启用时不读时钟。
    pub struct Clock(Option<Instant>);

    /// 线程本地的站点计时缓冲，用完交给 [`Hot::flush`]。
    pub struct Batch(Option<Inner>);

    impl Hot {
        pub(crate) const fn off() -> Self {
            Self {
                sink: None,
                detail: false,
            }
        }

        pub(crate) fn begin(hub: Option<&mw_telemetry::Telemetry>) -> Self {
            match hub.map(|t| t.hotspots()).filter(|h| h.enabled()) {
                Some(h) => Self {
                    detail: h.begin_tick(),
                    sink: Some(h.clone()),
                },
                None => Self::off(),
            }
        }

        /// 本拍是否做区域与站点级计时（已启用且轮到抽样）。
        pub fn detail(&self) -> bool {
            self.detail
        }

        /// 系统级计时，启用检测时才开始。
        pub fn system_clock(&self) -> Clock {
            Clock(self.sink.as_ref().map(|_| Instant::now()))
        }

        /// 站点级计时，仅抽样拍开始。
        pub fn site_clock(&self) -> Clock {
            Clock(self.detail.then(Instant::now))
        }

        /// 记一个系统本次推进的耗时与自报工作量。
        pub fn system(&self, name: &'static str, clock: Clock, work: u64) {
            if let (Some(h), Some(at)) = (&self.sink, clock.0) {
                h.system(name, at.elapsed().as_nanos() as u64, work);
            }
        }

        /// 新建站点缓冲，非抽样拍不记录。
        pub fn batch(&self) -> Batch {
            Batch(self.detail.then(Inner::default))
        }

        /// 提交缓冲。
        pub fn flush(&self, batch: Batch) {
            if let (Some(h), Some(b)) = (&self.sink, batch.0) {
                h.flush(b);
            }
        }
    }

    impl Batch {
        /// 记一次站点结算耗时，`grid` 用于换算所属区域。
        pub fn site(
            &mut self,
            clock: Clock,
            system: &'static str,
            grid: RegionGrid,
            pos: BlockPos,
        ) {
            if let (Some(b), Some(at)) = (&mut self.0, clock.0) {
                let r = grid.of_block(pos);
                let key = RegionKey {
                    x: r.x,
                    z: r.z,
                    shift: grid.shift() as u8,
                };
                b.site(
                    system,
                    key,
                    (pos.x, pos.y, pos.z),
                    at.elapsed().as_nanos() as u64,
                );
            }
        }

        /// 已知区域时的写法，避免重复换算。
        pub fn site_in(
            &mut self,
            clock: Clock,
            system: &'static str,
            region: RegionId,
            grid: RegionGrid,
            pos: BlockPos,
        ) {
            if let (Some(b), Some(at)) = (&mut self.0, clock.0) {
                let key = RegionKey {
                    x: region.x,
                    z: region.z,
                    shift: grid.shift() as u8,
                };
                b.site(
                    system,
                    key,
                    (pos.x, pos.y, pos.z),
                    at.elapsed().as_nanos() as u64,
                );
            }
        }
    }
}

#[cfg(not(feature = "telemetry"))]
mod on {
    use super::*;

    /// 本拍的检测状态（未启用 `telemetry` 特性，全部为空操作）。
    pub struct Hot;
    /// 一次计时（空操作）。
    pub struct Clock;
    /// 站点计时缓冲（空操作）。
    pub struct Batch;

    impl Hot {
        pub(crate) const fn off() -> Self {
            Self
        }
        /// 恒为假。
        pub fn detail(&self) -> bool {
            false
        }
        /// 空操作。
        pub fn system_clock(&self) -> Clock {
            Clock
        }
        /// 空操作。
        pub fn site_clock(&self) -> Clock {
            Clock
        }
        /// 空操作。
        pub fn system(&self, _: &'static str, _: Clock, _: u64) {}
        /// 空操作。
        pub fn batch(&self) -> Batch {
            Batch
        }
        /// 空操作。
        pub fn flush(&self, _: Batch) {}
    }

    impl Batch {
        /// 空操作。
        pub fn site(&mut self, _: Clock, _: &'static str, _: RegionGrid, _: BlockPos) {}
        /// 空操作。
        pub fn site_in(
            &mut self,
            _: Clock,
            _: &'static str,
            _: RegionId,
            _: RegionGrid,
            _: BlockPos,
        ) {
        }
    }
}

pub use on::{Batch, Clock, Hot};
