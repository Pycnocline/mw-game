//! 站点从管路取流体：每次推进后，从贴着站点的流体入口里抽。接口见 `mw_runtime::sites::supply_link`。

use crate::{FactoryState, SiteHost};
use mw_machine::Machine;
use mw_runtime::sites::supply_link::Piped;
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;

const AROUND: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 各站点的位置、想要的流体与毫升数。
type Thirsts = Vec<(BlockPos, &'static str, u32)>;

/// 一个登记了取流体的站点模块。
#[derive(Clone, Copy)]
pub(crate) struct FluidWatch {
    thirsts: fn(&SiteHost) -> Thirsts,
    target: &'static str,
}

fn thirsts<V: Piped + Send + Sync + 'static>(host: &SiteHost) -> Thirsts {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter_map(|(p, v)| {
            let (fluid, ml) = v.thirst()?;
            Some((BlockPos::new(p.x, p.y, p.z), fluid, ml))
        })
        .collect()
}

/// 从一个流体入口里抽至多 `ml` 毫升，返回实抽数。有出罐的是正经机器，它的料不动。
fn tap(m: &mut Machine, fluid: u32, ml: u32) -> u32 {
    if !m.tanks_out.is_empty() {
        return 0;
    }
    let mut got = 0;
    for tank in &m.tanks_in {
        let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
        if tank.contents().is_some_and(|(f, _)| f == fluid) {
            got += tank.drain(ml - got).map_or(0, |(_, n)| n);
        }
    }
    got
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）从贴着它的流体入口取流体。
    pub fn watch_fluid<V: Piped + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.fluids.push(FluidWatch {
            thirsts: thirsts::<V>,
            target,
        });
    }
}

impl FactoryState {
    /// 搬一轮：缺得最多的站点先取，一样多按位置升序，免得几座共用一个入口时排前面的独占。
    pub(crate) fn pump_site_fluids(&mut self) -> Result<(), String> {
        let Some(sites) = &mut self.sites else {
            return Ok(());
        };
        for w in sites.fluids.clone() {
            let mut thirsts = (w.thirsts)(sites);
            thirsts.sort_by_key(|&(_, _, want)| std::cmp::Reverse(want));
            for (pos, key, want) in thirsts {
                let Some(fluid) = self.industry.shop.fluid_id(key) else {
                    continue;
                };
                let mut got = 0;
                for d in AROUND {
                    if got < want {
                        let tap = |m: &mut Machine| tap(m, fluid, want - got);
                        got += self.industry.with_machine(pos.offset(d), tap).unwrap_or(0);
                    }
                }
                if got > 0 {
                    sites.command(w.target, "pour", pos, &format!("{key} {got}"))?;
                }
            }
        }
        Ok(())
    }
}
