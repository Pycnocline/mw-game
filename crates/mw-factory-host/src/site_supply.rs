//! 相邻站点供料：每次推进后，缺料站点从贴着它的供料站点取。接口见 `mw_runtime::sites::supply_link`。

use crate::SiteHost;
use mw_runtime::sites::supply_link::{Needs, Supplies};
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;

type Wants = Vec<(BlockPos, String, u32)>;

/// 一个登记了缺料或供料的站点模块。
#[derive(Clone, Copy)]
pub(crate) enum SupplyWatch {
    Needs(&'static str, fn(&SiteHost) -> Wants),
    Supplies(&'static str, fn(&SiteHost, BlockPos, &str) -> u32),
}

fn needs<V: Needs + Send + Sync + 'static>(host: &SiteHost) -> Wants {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter_map(|(p, v)| {
            let (kind, n) = v.need()?;
            Some((BlockPos::new(p.x, p.y, p.z), kind, n))
        })
        .collect()
}

fn supplies<V: Supplies + Send + Sync + 'static>(
    host: &SiteHost,
    pos: BlockPos,
    kind: &str,
) -> u32 {
    let at = mw_runtime::BlockPos::new(pos.x, pos.y, pos.z);
    host.snapshot::<SiteViews<V>>()
        .and_then(|views| views.get(&at).map(|v| v.supply(kind)))
        .unwrap_or(0)
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）缺料时向邻格取。
    pub fn watch_needs<V: Needs + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.supplies.push(SupplyWatch::Needs(target, needs::<V>));
    }

    /// 登记 `target` 站点（视图类型 `V`）可以向邻格供料。
    pub fn watch_supplies<V: Supplies + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.supplies
            .push(SupplyWatch::Supplies(target, supplies::<V>));
    }

    /// 按缺料站点位置升序、邻格固定顺序搬一轮。
    pub(crate) fn pump_supplies(&mut self) -> Result<(), String> {
        const AROUND: [[i32; 3]; 6] = [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ];
        let watches = self.supplies.clone();
        for w in &watches {
            let SupplyWatch::Needs(sink, wants) = *w else {
                continue;
            };
            for (pos, kind, mut left) in wants(self) {
                for d in AROUND {
                    let from = pos.offset(d);
                    for s in &watches {
                        let SupplyWatch::Supplies(source, has) = *s else {
                            continue;
                        };
                        let n = has(self, from, &kind).min(left);
                        if n == 0 {
                            continue;
                        }
                        self.command(source, "drain", from, &format!("{kind} {n}"))?;
                        self.command(sink, "fill", pos, &format!("{kind} {n}"))?;
                        left -= n;
                    }
                }
            }
        }
        Ok(())
    }
}
