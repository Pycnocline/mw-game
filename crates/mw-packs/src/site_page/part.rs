//! 大型发电设备部件的页面：右键哪一件，就说它所在的机组现在怎样，再列这一件管的读数。
//!
//! 写法和厂房设备组件的页面（`piece.rs`）一致；数据由工厂宿主查出 [`PartView`] 交进来。

use super::station::reason;
use super::{SitePage, SiteValue};
use mw_mod_powerplant::{Gauge, PartView, PlantStatus, PLANT_PARTS};

pub(super) fn is_block(block: &str) -> bool {
    PLANT_PARTS.iter().any(|p| p.block() == block)
}

fn row(gauge: Gauge) -> &'static str {
    match gauge {
        Gauge::Valve => "part_valve",
        Gauge::SteamHeld => "part_steam_held",
        Gauge::CondensateRoom => "part_condensate_room",
        Gauge::Output => "part_output",
        Gauge::SteamMade => "part_steam_made",
        Gauge::WaterHeld => "part_water_held",
        Gauge::Waiting => "part_waiting",
        Gauge::Ready => "part_ready",
    }
}

/// 部件页面。
pub fn part_page(view: &PartView) -> SitePage {
    let state = match view.status {
        None => "part_loose",
        Some(PlantStatus::Running) => "running",
        Some(PlantStatus::Idle(why)) => reason(why),
    };
    let mut rows = vec![("part_state".into(), SiteValue::Key(state.into()))];
    for &(gauge, n) in &view.gauges {
        rows.push((row(gauge).into(), SiteValue::Text(n.to_string())));
    }
    SitePage {
        kind: "part".into(),
        rows,
        actions: Vec::new(),
    }
}
