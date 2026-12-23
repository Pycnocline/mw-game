//! 厂房终端的页面：先说卡在哪、怎么解决，再列洁净度、台数和用电。
//!
//! 厂房状态不在站点模拟里，由工厂宿主查出 [`HallView`] 交进来；单机与服务端用同一份。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_plant::{Capability, HallView, Missing, Module, Stall};
use mw_world::BlockPos;

/// 终端方块名的前缀，后接厂房类型。
const TERMINAL: &str = "base:plant_terminal_";
/// 缺口一行一个坐标，最多列这么多行，其余只报总数。
const GAP_ROWS: usize = 8;
const GAP: &str = "plant_gap";

pub(super) fn is_block(block: &str) -> bool {
    block.starts_with(TERMINAL)
}

fn capability(c: Capability) -> &'static str {
    match c {
        Capability::Filter(_) => "plant_need_filter",
        Capability::Exhaust => "plant_need_exhaust",
        Capability::Scrubbing => "plant_need_scrubbing",
        Capability::Climate => "plant_need_climate",
        Capability::Antistatic => "plant_need_antistatic",
        Capability::Pressure => "plant_need_pressure",
        Capability::BlastProof => "plant_need_blast",
    }
}

/// 缺某种配套组件的说法；工序段直接写它的名字。
pub(super) fn lacking(m: Module) -> SiteValue {
    let key = match m {
        Module::Control => "piece_no_control",
        Module::Power => "piece_no_power",
        Module::Loader => "piece_no_loader",
        Module::Furnace => "piece_no_furnace",
        Module::Cooler => "piece_no_cooler",
        Module::Pump => "piece_no_pump",
        Module::Stage(name) => return SiteValue::Item(name.into()),
    };
    SiteValue::Key(key.into())
}

fn stall(s: Option<Stall>) -> SiteValue {
    let key = match s {
        None => "running",
        Some(Stall::Open) => "plant_open",
        Some(Stall::Checking) => "plant_checking",
        Some(Stall::Conditions) => "plant_conditions",
        Some(Stall::DoorOpen) => "plant_door",
        Some(Stall::Power) => "plant_power",
        Some(Stall::Dirty) => "plant_dirty",
        Some(Stall::NoDevices) => "plant_empty",
        Some(Stall::Module(m)) => return lacking(m),
        Some(Stall::SwitchedOff) => "piece_off",
        Some(Stall::Shared(_)) => "plant_shared",
        Some(Stall::Input(_)) => "plant_input",
        Some(Stall::Output(_)) => "plant_output",
    };
    SiteValue::Key(key.into())
}

/// 厂房页面。`short` 是缺的或堵住的那种料的稳定键与是否流体。
/// `prints` 是这种终端能用的图纸，厂房还没成形或里面还没有设备时各给一个按钮。
pub fn plant_page(view: &HallView, short: Option<(String, bool)>, prints: &[&str]) -> SitePage {
    let mut rows = vec![("plant_state".into(), stall(view.stall))];
    let mut text = |key: &'static str, v: String| rows.push((key.into(), SiteValue::Text(v)));
    if !view.gaps.is_empty() {
        text("plant_gaps", view.gaps.len().to_string());
    }
    for p in view.gaps.iter().take(GAP_ROWS) {
        text(GAP, format!("{} {} {}", p.x, p.y, p.z));
    }
    for m in &view.missing {
        match *m {
            Missing::Points {
                capability: c,
                have,
                need,
            } => text(capability(c), format!("{have} / {need}")),
            Missing::Grade { ceiling, need } => {
                text("plant_need_grade", format!("{ceiling}% / {need}%"));
            }
            Missing::TooDeep(depth) => text("plant_too_deep", depth.to_string()),
        }
    }
    if view.formed {
        if view.required > 0 {
            let clean = format!("{}% / {}%", view.cleanliness, view.required);
            text("plant_clean", clean);
        }
        if view.open_doors > 0 {
            text("plant_doors", view.open_doors.to_string());
        }
        text("plant_devices", format!("{} / {}", view.busy, view.devices));
        text("plant_demand", view.demand.to_string());
    }
    let label = match view.stall {
        Some(Stall::Input(_)) => Some("plant_short"),
        Some(Stall::Output(_)) => Some("plant_blocked"),
        _ => None,
    };
    if let (Some(label), Some((key, fluid))) = (label, short) {
        let value = match fluid {
            true => SiteValue::Fluid(key),
            false => SiteValue::Item(key),
        };
        rows.insert(1, (label.into(), value));
    }
    SitePage {
        kind: "plant".into(),
        rows,
        actions: { prints.iter() }
            .filter(|_| !view.formed || view.devices == 0)
            .map(|id| SiteAction {
                key: format!("print_{id}").into(),
                target: "".into(),
                op: "".into(),
                args: "".into(),
            })
            .collect(),
    }
}

/// 页面上一行若是缺口坐标，解出那一格，客户端据此在世界里高亮。
pub fn gap_cell(key: &str, value: &SiteValue) -> Option<BlockPos> {
    let SiteValue::Text(text) = value else {
        return None;
    };
    let mut parts = text.split(' ').map(|v| v.parse().ok());
    let mut next = || parts.next()?;
    (key == GAP).then_some(())?;
    Some(BlockPos::new(next()?, next()?, next()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> HallView {
        HallView {
            terminal: BlockPos::new(0, 0, 0),
            checking: false,
            formed: true,
            gaps: Vec::new(),
            stall: None,
            open_doors: 0,
            missing: Vec::new(),
            cleanliness: 97,
            required: 90,
            depth: 1,
            devices: 4,
            busy: 3,
            demand: 12,
        }
    }

    fn row(page: &SitePage, key: &str) -> Option<SiteValue> {
        let mut rows = page.rows.iter();
        rows.find(|r| r.0 == key).map(|r| r.1.clone())
    }

    #[test]
    fn a_leaking_hall_lists_its_gaps_through_the_wire() {
        let gaps: Vec<_> = (0..20).map(|x| BlockPos::new(x, -3, 7)).collect();
        let view = HallView {
            formed: false,
            stall: Some(Stall::Open),
            gaps: gaps.clone(),
            ..view()
        };
        let page = SitePage::decode(&plant_page(&view, None, &[]).encode()).unwrap();
        assert_eq!(row(&page, "plant_gaps"), Some(SiteValue::Text("20".into())));
        let cells: Vec<_> = page
            .rows
            .iter()
            .filter_map(|(k, v)| gap_cell(k, v))
            .collect();
        assert_eq!(cells, gaps[..GAP_ROWS]);
        assert_eq!(row(&page, "plant_devices"), None);
    }

    #[test]
    fn a_starved_hall_names_what_it_lacks() {
        let view = HallView {
            stall: Some(Stall::Input(mw_mod_plant::Res::Item(3))),
            ..view()
        };
        let page = plant_page(&view, Some(("rod_silicon".into(), false)), &[]);
        assert_eq!(page.rows[0].1, SiteValue::Key("plant_input".into()));
        assert_eq!(page.rows[1].1, SiteValue::Item("rod_silicon".into()));
        assert_eq!(
            row(&page, "plant_clean"),
            Some(SiteValue::Text("97% / 90%".into()))
        );
    }

    #[test]
    fn a_blocked_hall_names_what_is_stuck() {
        let view = HallView {
            stall: Some(Stall::Output(mw_mod_plant::Res::Fluid(3))),
            ..view()
        };
        let page = plant_page(&view, Some(("light_gas".into(), true)), &[]);
        assert_eq!(page.rows[0].1, SiteValue::Key("plant_output".into()));
        assert_eq!(page.rows[1].0, "plant_blocked");
        assert_eq!(page.rows[1].1, SiteValue::Fluid("light_gas".into()));
    }
}
