//! 港口调度台的页面：航线号、对岸、船到哪了、堆场里有什么；停着时先说缺什么。
//!
//! 换航线的按钮键就是要发的设置文本（`lane:<号>`），客户端原样发给调度台。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_seaport::{DockStall, DockView, Stock, MAX_ROUTE};
use mw_world::BlockPos;

/// 调度台的方块名。
const DESK: &str = "base:dock_office_t4";
/// 换航线按钮的键前缀，与工厂设置命令相同。
const LANE: &str = "lane:";
/// 堆场各列最多的这么多种，免得页面太长。
const LISTED: usize = 6;

pub(super) fn is_block(block: &str) -> bool {
    mw_world::glow::base_name(block) == DESK
}

fn reason(why: DockStall) -> &'static str {
    match why {
        DockStall::NoRoute => "dock_no_route",
        DockStall::NoPartner => "dock_no_partner",
        DockStall::RouteTaken => "dock_route_taken",
        DockStall::NoCrane => "dock_no_crane",
        DockStall::NoWater => "dock_no_water",
        DockStall::Power => "plant_power",
        DockStall::YardFull => "dock_yard_full",
    }
}

/// 几个换航线的按钮：前后各一号、前后各十号，通航时再给一个停航。
fn routes(now: u16) -> Vec<SiteAction> {
    let mut to: Vec<u16> = [-10, -1, 1, 10]
        .into_iter()
        .filter_map(|step| now.checked_add_signed(step))
        .filter(|n| (1..=MAX_ROUTE).contains(n))
        .collect();
    if now > 0 {
        to.push(0);
    }
    let button = |n: u16| SiteAction {
        key: format!("{LANE}{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    };
    to.into_iter().map(button).collect()
}

/// 调度台页面。`at` 是这座调度台的位置，`name` 把物品编号换成稳定键，查不到的不列。
pub fn dock_page(at: BlockPos, view: &DockView, name: impl Fn(u32) -> Option<String>) -> SitePage {
    let text = SiteValue::Text;
    let state = view.stall.map_or("running", reason);
    let mut rows = vec![("dock_state".into(), SiteValue::Key(state.into()))];
    let mut row = |k: &'static str, v: SiteValue| rows.push((k.into(), v));
    if view.route > 0 {
        row("dock_route", text(view.route.to_string()));
    }
    if let Some(p) = view.partner {
        row("dock_partner", text(format!("{} {} {}", p.x, p.y, p.z)));
    }
    row("dock_cranes", text(view.cranes.to_string()));
    if let Some(ship) = &view.voyage {
        let here = ship.from == [at.x, at.y, at.z];
        match ship.left_ms {
            Some(left) => {
                let key = if here { "dock_leaving" } else { "dock_coming" };
                row(key, text(left.div_ceil(1000).to_string()));
            }
            None => {
                let place = if here { "dock_here" } else { "dock_there" };
                row("dock_ship", SiteValue::Key(place.into()));
            }
        }
        row("dock_loaded", text(ship.loaded.to_string()));
    }
    let mut yard = |stock: &Stock, what: &'static str| {
        let mut all: Vec<(u32, u64)> = stock.iter().map(|(&i, &n)| (i, n)).collect();
        all.sort_by_key(|&(i, n)| (std::cmp::Reverse(n), i));
        for (item, n) in all.into_iter().take(LISTED) {
            if let Some(key) = name(item) {
                row(what, SiteValue::Item(key));
                row("dock_count", text(n.to_string()));
            }
        }
    };
    yard(&view.outbound, "dock_outbound");
    yard(&view.inbound, "dock_inbound");
    SitePage {
        kind: "dock".into(),
        rows,
        actions: routes(view.route),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(now: u16) -> Vec<String> {
        routes(now).iter().map(|a| a.key.to_string()).collect()
    }

    #[test]
    fn route_buttons_stay_within_the_allowed_numbers() {
        assert_eq!(keys(0), ["lane:1", "lane:10"]);
        assert_eq!(keys(5), ["lane:4", "lane:6", "lane:15", "lane:0"]);
        assert_eq!(keys(MAX_ROUTE), ["lane:989", "lane:998", "lane:0"]);
    }
}
