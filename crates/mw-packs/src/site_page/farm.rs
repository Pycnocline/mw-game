//! 农区站点页：鱼塘、鱼篓、汁嘴、苗圃、集雨桶、农场管理器和温室（含种子库）。
//!
//! 产物还不能进背包，页面只显示待取数量，不给取走按钮。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_farm::{
    zone_choices, FarmDeviceSnapshot, FarmDeviceView, FarmManagerSnapshot, FarmManagerView,
    GreenhouseSnapshot, DEVICE_BLOCKS, FARM_DEVICES_ID, FARM_MANAGER_ID, GREENHOUSE_BLOCKS,
    MANAGER_BLOCK,
};
use mw_runtime::{BlockPos, World};
use std::borrow::Cow;

type Rows = Vec<(Cow<'static, str>, SiteValue)>;

pub(super) fn is_block(name: &str) -> bool {
    name == MANAGER_BLOCK
        || DEVICE_BLOCKS
            .iter()
            .chain(&GREENHOUSE_BLOCKS)
            .any(|d| d.0 == name)
}

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let pos = BlockPos::new(x, y, z);
    if let Some((_, views)) = sim.snapshot::<FarmDeviceSnapshot>() {
        if let Some(view) = views.get(&pos) {
            return Some(device(view));
        }
    }
    if let Some((_, views)) = sim.snapshot::<GreenhouseSnapshot>() {
        if let Some(view) = views.get(&pos) {
            return Some(super::greenhouse::page(view));
        }
    }
    let (_, views) = sim.snapshot::<FarmManagerSnapshot>()?;
    views.get(&pos).map(|v| manager(v))
}

pub(super) fn text(v: impl ToString) -> SiteValue {
    SiteValue::Text(v.to_string())
}

pub(super) fn act(
    key: impl Into<Cow<'static, str>>,
    target: &'static str,
    op: &'static str,
    args: impl Into<Cow<'static, str>>,
) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: target.into(),
        op: op.into(),
        args: args.into(),
    }
}

fn device(view: &FarmDeviceView) -> SitePage {
    let at = |key, op, args: &'static str| act(key, FARM_DEVICES_ID, op, args);
    let mut rows: Rows = Vec::new();
    let mut actions = Vec::new();
    let (needs_around, supply) = match view.kind {
        "pond" | "large_pond" => {
            actions.push(at("feed", "feed", "4"));
            (true, Some("feed"))
        }
        "nursery" => {
            actions.push(at("water", "water", "4"));
            actions.push(at(
                "load_oak_birch",
                "load",
                "base:sapling_oak base:sapling_birch",
            ));
            actions.push(at(
                "load_pine_maple",
                "load",
                "base:sapling_pine base:sapling_maple",
            ));
            (false, Some("water"))
        }
        "rain_catcher" => (false, None),
        _ => (true, None),
    };
    if needs_around {
        let state = if view.placed_well {
            "placed_ok"
        } else {
            "placed_bad"
        };
        rows.push(("farm_place".into(), SiteValue::Key(state.into())));
    }
    if let Some(what) = supply {
        rows.push((format!("farm_{what}").into(), text(view.supply)));
    }
    rows.push(("farm_pending".into(), text(view.pending)));
    rows.push(("farm_progress".into(), text(view.progress_ms / 1000)));
    SitePage {
        kind: view.kind.into(),
        rows,
        actions,
    }
}

fn manager(view: &FarmManagerView) -> SitePage {
    let at = |key: String, op, args: String| act(key, FARM_MANAGER_ID, op, args);
    let outputs: Vec<String> = view
        .outputs
        .iter()
        .map(|(id, n)| format!("{id} ×{n}"))
        .collect();
    let mut rows: Rows = vec![
        (
            "farm_cells".into(),
            text(format!("{} / {}", view.planted, view.cells)),
        ),
        ("farm_fertilizer".into(), text(view.fertilizer)),
        ("farm_water_micro".into(), text(view.water_micro)),
        (
            "farm_outputs".into(),
            if outputs.is_empty() {
                SiteValue::Key("empty".into())
            } else {
                text(outputs.join("，"))
            },
        ),
    ];
    let mut actions = vec![
        at("add_crop".into(), "module", "add crop".into()),
        at("add_tree".into(), "module", "add tree".into()),
        at("remove_module".into(), "module", "remove".into()),
        at("fertilize".into(), "supply", "4 0".into()),
        at("irrigate".into(), "supply", "0 1000".into()),
    ];
    for (i, zone) in view.zones.iter().enumerate() {
        let names = zone_choices(zone.trees);
        let current = zone
            .choice
            .as_ref()
            .and_then(|c| names.iter().position(|n| n == c));
        let next = &names[current.map_or(0, |c| (c + 1) % names.len())];
        let value = zone
            .choice
            .as_deref()
            .map_or("zone_none", |c| c.strip_prefix("base:").unwrap_or(c));
        rows.push((
            format!("farm_zone{i}").into(),
            SiteValue::Key(value.to_owned().into()),
        ));
        actions.push(at(format!("zone{i}"), "zone", format!("{i} {next}")));
    }
    SitePage {
        kind: "farm_manager".into(),
        rows,
        actions,
    }
}
