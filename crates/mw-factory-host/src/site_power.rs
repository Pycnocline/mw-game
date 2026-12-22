//! 站点从电网取电：做法与监控探头相同（见 `camera_power`），贴着线缆的站点按它报的需求申请功率，
//! 分配结果用站点命令 `power 0|1` 喂回。站点只需在视图上实现 [`Powered`]。

use crate::{FactoryState, SiteHost};
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;

/// 站点负载的端口序号起点，与探头的序号错开。
pub(crate) const SEQ_BASE: u32 = 1 << 20;

/// 各站点的位置、需求与当前供电状态。
type Demands = Vec<(BlockPos, u64, bool)>;

/// 一个登记了取电的站点模块。
#[derive(Clone, Copy)]
pub(crate) struct PowerWatch {
    demands: fn(&SiteHost) -> Demands,
    target: &'static str,
}

fn demands<V: Powered + Send + Sync + 'static>(host: &SiteHost) -> Demands {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter(|(_, v)| v.demand_per_s() > 0)
        .map(|(p, v)| {
            let pos = BlockPos::new(p.x, p.y, p.z);
            (pos, v.demand_per_s(), v.powered())
        })
        .collect()
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）从电网取电。
    pub fn watch_power<V: Powered + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.powers.push(PowerWatch {
            demands: demands::<V>,
            target,
        });
    }

    fn power_demands(&self) -> Vec<(&'static str, BlockPos, u64, bool)> {
        self.powers
            .iter()
            .flat_map(|w| {
                (w.demands)(self)
                    .into_iter()
                    .map(|(p, d, on)| (w.target, p, d, on))
            })
            .collect()
    }
}

impl FactoryState {
    /// 推进前把取电站点的申请对齐现有线缆。
    pub(crate) fn sync_site_loads(&mut self) {
        let want = self.sites.as_ref().map_or_else(Vec::new, |s| {
            s.power_demands()
                .into_iter()
                .map(|(_, p, d, _)| (p, d))
                .collect()
        });
        self.site_loads.sync(&mut self.industry.shop.factory, want);
    }

    /// 把本段求解结果喂给站点。
    pub(crate) fn apply_site_power(&mut self) -> Result<(), String> {
        let results = self.site_loads.results();
        let Some(sites) = &mut self.sites else {
            return Ok(());
        };
        for (target, pos, _, was) in sites.power_demands() {
            let on = results.iter().any(|&(p, on)| p == pos && on);
            if on != was {
                sites.command(target, "power", pos, if on { "1" } else { "0" })?;
            }
        }
        Ok(())
    }
}
