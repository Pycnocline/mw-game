//! 注谐台站点页：台上物品、稳定度、还缺的谐质与配方按钮。物品经背包放入、出货盘取出。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{recipe_ingredients, stability_of, TableView, INFUSION_RECIPES, TABLE_ID};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, World};
use std::borrow::Cow;

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<TableView>>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn action(key: String, op: &'static str, args: &'static str) -> SiteAction {
    let target: &'static str = if op.is_empty() { "" } else { TABLE_ID };
    SiteAction {
        key: key.into(),
        target: target.into(),
        op: op.into(),
        args: args.into(),
    }
}

fn page(view: &TableView) -> SitePage {
    let state = match &view.missing {
        None => "idle",
        Some(_) if view.done => "done",
        Some(_) if view.tank.is_some() => "infusing",
        Some(_) => "no_essence",
    };
    let mut rows: Vec<(Cow<'static, str>, SiteValue)> =
        vec![("table".into(), SiteValue::Key(state.into()))];
    for (i, item) in view.items.iter().enumerate() {
        let key = if i == 0 { "center" } else { "pedestal" };
        rows.push((key.into(), SiteValue::Item(item.clone())));
    }
    if view.items.len() > 1 {
        let st = stability_of(&view.items, 0);
        rows.push(("stability".into(), SiteValue::Text(st.value.to_string())));
    }
    if let Some(missing) = &view.missing {
        for (e, n) in missing.iter() {
            let value = format!("{} {n}", e.key());
            rows.push(("missing".into(), SiteValue::Text(value)));
        }
    }
    let mut actions = Vec::new();
    if view.missing.is_none() {
        actions.extend(
            recipe_ingredients()
                .iter()
                .map(|item| action(format!("put:{item}:1"), "", "")),
        );
        if !view.items.is_empty() {
            actions.extend(
                INFUSION_RECIPES
                    .iter()
                    .map(|r| action(format!("infuse_{}", r.id), "infuse", r.id)),
            );
            actions.push(action("table_clear".to_owned(), "clear", ""));
        }
    }
    SitePage {
        kind: "infusion".into(),
        rows,
        actions,
    }
}
