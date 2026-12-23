//! 厂房设备组件的页面：右键哪一块，就说哪一块管的事。
//!
//! 工位说自己在做什么；控制柜说整组开了几个工位、还缺什么；配电柜说用电；上下料台说料够不够。

use super::plant::lacking;
use super::{SitePage, SiteValue};
use mw_mod_plant::{Module, PieceView, Res};

/// 组件页面。`name` 把物料换成稳定键与是否流体，查不到的不列。
pub fn piece_page(view: &PieceView, name: impl Fn(Res) -> Option<(String, bool)>) -> SitePage {
    let key = |k: &'static str| SiteValue::Key(k.into());
    let text = |v: String| SiteValue::Text(v);
    let state = match (view.running, view.lacking.is_empty()) {
        (true, _) => "running",
        (false, true) => "piece_waiting",
        (false, false) => "piece_stopped",
    };
    let mut rows = vec![("plant_state".into(), key(state))];
    let missing = view
        .lacking
        .iter()
        .map(|&m| ("piece_missing".into(), key(lacking(m))));
    rows.extend(missing);
    let mut row = |k: &'static str, v: SiteValue| rows.push((k.into(), v));
    let mut goods = |list: &[(Res, u64)], what: &'static str, held: &'static str| {
        for &(res, n) in list {
            if let Some((key, fluid)) = name(res) {
                let value = match fluid {
                    true => SiteValue::Fluid(key),
                    false => SiteValue::Item(key),
                };
                row(what, value);
                row(held, text((n / res.per_piece().max(1)).to_string()));
            }
        }
    };
    if matches!(view.module, None | Some(Module::Loader)) {
        goods(&view.inputs, "piece_input", "piece_held");
        goods(&view.outputs, "piece_output", "piece_held");
    }
    if view.module.is_some() {
        row(
            "piece_stations",
            text(format!("{} / {}", view.busy, view.stations)),
        );
    }
    if view.module == Some(Module::Control) {
        for &(m, n) in &view.modules {
            let label = match m {
                Module::Control => "piece_controls",
                Module::Power => "piece_powers",
                Module::Loader => "piece_loaders",
            };
            row(label, text(n.to_string()));
        }
    }
    if view.module == Some(Module::Power) {
        row("plant_demand", text(view.demand.to_string()));
    }
    SitePage {
        kind: "piece".into(),
        rows,
        actions: Vec::new(),
    }
}
