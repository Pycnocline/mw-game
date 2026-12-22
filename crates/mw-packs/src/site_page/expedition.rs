//! 废城地图三种站点的页面：缺口、水位与柜内存量；交料按钮走通用的放入命令。

use super::{SiteAction, SitePage, SiteValue};
use mw_expedition::map::{DEPOT, LOCKER, PUMP};
use mw_mod_expedition::{DepotSnapshot, LockerSnapshot, PumpSnapshot, PumpState};
use mw_runtime::{BlockPos, World};
use std::borrow::Cow;

type Rows = Vec<(Cow<'static, str>, SiteValue)>;

pub(super) fn is_block(name: &str) -> bool {
    [DEPOT, PUMP, LOCKER].contains(&name)
}

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let pos = BlockPos::new(x, y, z);
    if let Some(view) = sim
        .snapshot::<DepotSnapshot>()
        .and_then(|(_, v)| v.get(&pos))
    {
        let (mut rows, actions) = order(&view.rows);
        let state = if view.lit { "lit" } else { "dark" };
        rows.push(("exp_lamps".into(), SiteValue::Key(state.into())));
        return Some(page("exp_depot", rows, actions));
    }
    if let Some(view) = sim
        .snapshot::<PumpSnapshot>()
        .and_then(|(_, v)| v.get(&pos))
    {
        let (mut rows, actions) = order(&view.rows);
        let state = match view.state {
            PumpState::Broken => "broken",
            PumpState::NoPower => "no_power",
            PumpState::Pumping => "pumping",
            PumpState::Opening => "opening",
            PumpState::Open => "open",
        };
        rows.push((
            "exp_water".into(),
            SiteValue::Text(view.water_l.to_string()),
        ));
        rows.push(("exp_pump".into(), SiteValue::Key(state.into())));
        return Some(page("exp_pump", rows, actions));
    }
    let (_, lockers) = sim.snapshot::<LockerSnapshot>()?;
    let view = lockers.get(&pos)?;
    let state = if view.left.is_empty() {
        "locker_empty"
    } else {
        "locker_full"
    };
    let rows = vec![("exp_locker".into(), SiteValue::Key(state.into()))];
    Some(page("exp_locker", rows, Vec::new()))
}

fn page(kind: &'static str, rows: Rows, actions: Vec<SiteAction>) -> SitePage {
    SitePage {
        kind: kind.into(),
        rows,
        actions,
    }
}

/// 工程单的缺口行，以及“交一件”“交齐缺口”两种按钮。
fn order(lines: &[(&str, u32, u32)]) -> (Rows, Vec<SiteAction>) {
    let put = |item: &str, n: u32| SiteAction {
        key: format!("put:{item}:{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    };
    let mut rows = Rows::new();
    let mut actions = Vec::new();
    for &(item, have, total) in lines {
        rows.push((
            format!("exp_need_{item}").into(),
            SiteValue::Text(format!("{have} / {total}")),
        ));
        let left = total - have;
        if left > 1 {
            actions.push(put(item, 1));
        }
        if left > 0 {
            actions.push(put(item, left));
        }
    }
    (rows, actions)
}
