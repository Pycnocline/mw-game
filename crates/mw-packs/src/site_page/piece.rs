//! 厂房设备组件的页面：右键哪一块，就说哪一块管的事。
//!
//! 工位说自己在做什么；控制柜说整组开了几个工位、还缺什么；配电柜说用电；上下料台说料够不够；
//! 工序段说带着几个工位。

use super::plant::lacking;
use super::{SiteAction, SitePage, SiteValue};
use mw_mod_plant::{Module, PieceView, Res};

/// 控制柜“启动”按钮的键。
pub const SWITCH_ON: &str = "rig_on";
/// 控制柜“停机”按钮的键。
pub const SWITCH_OFF: &str = "rig_off";

/// 控制柜的按钮：开着的给“停”，关着的给“开”。
fn switch(on: bool) -> SiteAction {
    SiteAction {
        key: if on { SWITCH_OFF } else { SWITCH_ON }.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

/// 单独放着、还没归进厂房或挨着机器的组件：`hosts` 是能收它的厂房终端和机器的方块名，不带 `base:`。
/// 柜子哪种机器都能用，名单为空。
pub fn lone_page(hosts: &[&'static str]) -> SitePage {
    let state = SiteValue::Key(
        if hosts.is_empty() {
            "piece_idle"
        } else {
            "piece_lone"
        }
        .into(),
    );
    let mut rows = vec![("plant_state".into(), state)];
    let host = |h: &&'static str| {
        let row = match h.starts_with("plant_terminal_") {
            true => "piece_hall",
            false => "piece_host",
        };
        (row.into(), SiteValue::Item((*h).into()))
    };
    rows.extend(hosts.iter().map(host));
    SitePage {
        kind: "piece".into(),
        rows,
        actions: Vec::new(),
    }
}

/// 组件页面。`name` 把物料换成稳定键与是否流体，查不到的不列。
pub fn piece_page(view: &PieceView, name: impl Fn(Res) -> Option<(String, bool)>) -> SitePage {
    let key = |k: &'static str| SiteValue::Key(k.into());
    let text = |v: String| SiteValue::Text(v);
    let shut = view.off > 0 && view.lacking.contains(&Module::Control);
    let state = match (view.running, view.lacking.is_empty()) {
        _ if view.on == Some(false) => "piece_off",
        (true, _) => "running",
        (false, true) => "piece_waiting",
        (false, false) => "piece_stopped",
    };
    let mut rows = vec![("plant_state".into(), key(state))];
    // 关着的控制柜在旁边，就别叫玩家再去补一台。
    let missing = view.lacking.iter().map(|&m| {
        let why = match m {
            Module::Control if shut => key("piece_off"),
            m => lacking(m),
        };
        ("piece_missing".into(), why)
    });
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
                Module::Stage(name) => {
                    row("piece_stage", SiteValue::Item(name.into()));
                    "piece_count"
                }
                Module::Control => "piece_controls",
                Module::Power => "piece_powers",
                Module::Loader => "piece_loaders",
                Module::Furnace => "piece_furnaces",
                Module::Cooler => "piece_coolers",
                Module::Pump => "piece_pumps",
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
        actions: view.on.into_iter().map(switch).collect(),
    }
}
