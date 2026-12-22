//! 基因实验室页面：培养罐与实验台状态、耗材放入、个体放取与取样。

use super::{SiteAction, SitePage, SiteValue};
use mw_runtime::World;

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    use mw_mod_culture::{CultureSnapshot, CULTURE_ID};
    let (_, views) = sim.snapshot::<CultureSnapshot>()?;
    let view = views.get(&mw_runtime::BlockPos::new(x, y, z))?;
    let act = |key: &'static str, op: &'static str, args: &'static str| SiteAction {
        key: key.into(),
        target: CULTURE_ID.into(),
        op: op.into(),
        args: args.into(),
    };
    let stock: Vec<String> = view
        .stock
        .iter()
        .map(|(id, n)| format!("{id} ×{n}"))
        .collect();
    let lab_state = match (&view.lab_stall, view.busy) {
        (Some(_), _) => "stalled",
        (None, true) => "busy",
        (None, false) => "idle",
    };
    let vat_state = if view.vat_stall.is_some() {
        "stalled"
    } else {
        "running"
    };
    let (known, total) = view.bank;
    let put = |item: String, n: u32| SiteAction {
        key: format!("put:{item}:{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    };
    let mut supplies = Vec::new();
    if view.needs_strain() {
        supplies.extend(["yeast", "enzyme", "culture"].map(|s| put(format!("strain_{s}"), 1)));
    } else {
        supplies.push(act("strain_out", "remove", ""));
    }
    supplies
        .extend(mw_mod_culture::SUPPLY_ITEMS.map(|i| put(i.into(), mw_mod_culture::SUPPLY_BATCH)));
    let mut page = SitePage {
        kind: "lab".into(),
        rows: vec![
            ("bank".into(), SiteValue::Text(format!("{known} / {total}"))),
            ("lab".into(), SiteValue::Key(lab_state.into())),
            ("vat".into(), SiteValue::Key(vat_state.into())),
            ("colony".into(), SiteValue::Text(view.colony.to_string())),
            (
                "genomes".into(),
                SiteValue::Text(view.genomes.len().to_string()),
            ),
            (
                "stock".into(),
                if stock.is_empty() {
                    SiteValue::Key("empty".into())
                } else {
                    SiteValue::Text(stock.join("，"))
                },
            ),
        ],
        actions: vec![
            act("power_on", "power", "32 64"),
            act("power_off", "power", "0 0"),
            act("nutrient_on", "nutrient", "true"),
            act("nutrient_off", "nutrient", "false"),
        ],
    };
    page.actions.extend(supplies);
    let specimen = view.specimen();
    let sex = match &specimen {
        Some((true, _)) => "queen",
        Some((false, _)) => "drone",
        None => "empty",
    };
    page.rows
        .push(("specimen".into(), SiteValue::Key(sex.into())));
    // 放取个体要动背包，由客户端处理，不走站点命令。
    for key in ["specimen_queen", "specimen_drone", "specimen_take"] {
        page.actions.push(SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        });
    }
    if let Some((_, allele)) = &view.target {
        page.rows
            .push(("target".into(), SiteValue::Key(allele.clone().into())));
        page.actions.push(act("next_target", "next_target", ""));
    }
    if let Some((_, hex)) = specimen {
        if view.target.is_some() {
            page.actions.push(act("inject", "inject_first", ""));
        }
        page.actions
            .push(act("acclimate_temp", "acclimate_first", "temp_tol"));
        page.actions
            .push(act("acclimate_humid", "acclimate_first", "humid_tol"));
        for locus in [
            "species",
            "work",
            "life",
            "fecundity",
            "temp_tol",
            "humid_tol",
        ] {
            page.actions.push(SiteAction {
                key: format!("sample_{locus}").into(),
                target: CULTURE_ID.into(),
                op: "sample".into(),
                args: format!("{hex} {locus}").into(),
            });
        }
    }
    Some(page)
}
