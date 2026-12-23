//! 站点向电网供能：视图实现 [`Generates`] 的站点各开一个燃料型电源端子。
//!
//! 每个推进段开始时把电源缓冲设成站点现有的能量，段末把电网用掉的量用 `burned 毫单位` 记回站点。
//! 能量只记在站点里，缓冲只是镜像，所以读档、拆装和切片都不会多出或丢掉能量。

use crate::{FactoryState, SiteHost};
use mw_machine::{SiteKind, SiteSpec};
use mw_power::SourceKind;
use mw_runtime::sites::power_link::{Generates, CROWD_RADIUS};
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;

/// 端子所有者名。
const OWNER: &str = "site_generation";
/// 发电站点的接口档位。
const TIER: u8 = 1;
/// 取用顺序：副产物先于烧正经燃料的发电机。
const PRIORITY: u8 = 2;

#[derive(Clone)]
struct Row {
    target: &'static str,
    pos: BlockPos,
    offer: u64,
    max: u64,
    crowd: Option<&'static str>,
}

/// 一个登记了供能的站点模块。
#[derive(Clone, Copy)]
pub(crate) struct GenerationWatch {
    rows: fn(&SiteHost, &'static str) -> Vec<Row>,
    target: &'static str,
}

/// 本段开着的电源：目标、位置、端子序号、段初缓冲。
#[derive(Default)]
pub(crate) struct Generation {
    open: Vec<(&'static str, BlockPos, usize, u64)>,
    wired: bool,
}

fn rows<V: Generates + Send + Sync + 'static>(host: &SiteHost, target: &'static str) -> Vec<Row> {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter(|(_, v)| v.max_output() > 0)
        .map(|(p, v)| Row {
            target,
            pos: BlockPos::new(p.x, p.y, p.z),
            offer: v.offer_mu(),
            max: v.max_output(),
            crowd: v.crowd(),
        })
        .collect()
}

fn near(a: BlockPos, b: BlockPos) -> bool {
    let d = |a: i32, b: i32| a.abs_diff(b) <= CROWD_RADIUS as u32;
    d(a.x, b.x) && d(a.y, b.y) && d(a.z, b.z)
}

/// 同组且挨得近的各减半（至少留 1）。
fn crowded(rows: &[Row]) -> Vec<u64> {
    rows.iter()
        .map(|r| {
            let close = |o: &Row| o.pos != r.pos && o.crowd == r.crowd && near(o.pos, r.pos);
            if r.crowd.is_some() && rows.iter().any(close) {
                (r.max / 2).max(1)
            } else {
                r.max
            }
        })
        .collect()
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）给电网供能。
    pub fn watch_generation<V: Generates + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.generators.push(GenerationWatch {
            rows: rows::<V>,
            target,
        });
    }

    fn generator_rows(&self) -> Vec<Row> {
        self.generators
            .iter()
            .flat_map(|w| (w.rows)(self, w.target))
            .collect()
    }
}

impl FactoryState {
    /// 推进前按站点现状开电源、装缓冲。
    pub(crate) fn sync_site_generation(&mut self) {
        self.generation.open.clear();
        let rows = self
            .sites
            .as_ref()
            .map_or_else(Vec::new, SiteHost::generator_rows);
        if rows.is_empty() && !self.generation.wired {
            return;
        }
        self.generation.wired = !rows.is_empty();
        let want: Vec<(BlockPos, SiteSpec)> = rows
            .iter()
            .zip(crowded(&rows))
            .map(|(r, max_output)| {
                let kind = SiteKind::Source {
                    kind: SourceKind::Fuel,
                    max_output,
                };
                let spec = SiteSpec {
                    tier: TIER,
                    width: 1,
                    priority: PRIORITY,
                    kind,
                };
                (r.pos, spec)
            })
            .collect();
        let factory = &mut self.industry.shop.factory;
        factory.set_site_terminals_for(OWNER, &want);
        for r in rows {
            let Some(i) = factory.power.site_source(r.pos) else {
                continue;
            };
            let grid = factory.plant.grid_mut();
            grid.take_fuel(i);
            grid.add_fuel(i, r.offer);
            self.generation.open.push((r.target, r.pos, i, r.offer));
        }
    }

    /// 电网结算后把用掉的能量记回站点。
    pub(crate) fn apply_site_generation(&mut self) -> Result<(), String> {
        let Some(sites) = &mut self.sites else {
            return Ok(());
        };
        let grid = self.industry.shop.factory.plant.grid();
        for &(target, pos, i, offered) in &self.generation.open {
            let used = offered.saturating_sub(grid.fuel(i));
            if used > 0 {
                sites.command(target, "burned", pos, &used.to_string())?;
            }
        }
        Ok(())
    }
}
