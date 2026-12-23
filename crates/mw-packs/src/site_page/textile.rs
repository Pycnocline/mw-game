//! 缝纫台与富集台站点页：台上有什么，以及放料、缝制、退料的按钮。成品从出货盘取。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{EnrichView, SewingView, ENRICH_ID, ENRICH_ORES, SEWING_ID};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, World};
use std::borrow::Cow;

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let pos = BlockPos::new(x, y, z);
    if let Some((_, views)) = sim.snapshot::<SiteViews<SewingView>>() {
        if let Some(view) = views.get(&pos) {
            return Some(sewing(view));
        }
    }
    let (_, views) = sim.snapshot::<SiteViews<EnrichView>>()?;
    views.get(&pos).map(|v| enriching(v))
}

fn action(key: impl Into<Cow<'static, str>>, target: &str, op: &str, args: &str) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: target.to_owned().into(),
        op: op.to_owned().into(),
        args: args.to_owned().into(),
    }
}

fn sewing(view: &SewingView) -> SitePage {
    let mut actions = vec![
        action("put:cloth:4", "", "", ""),
        action("put:cloth:8", "", "", ""),
        action("sew_jacket", SEWING_ID, "sew", "jacket"),
        action("sew_hood", SEWING_ID, "sew", "hood"),
    ];
    if view.cloth > 0 {
        actions.push(action("cloth_back", SEWING_ID, "withdraw", ""));
    }
    SitePage {
        kind: "sewing".into(),
        rows: vec![("cloth".into(), SiteValue::Text(view.cloth.to_string()))],
        actions,
    }
}

fn enriching(view: &EnrichView) -> SitePage {
    let mut rows: Vec<(Cow<'static, str>, SiteValue)> =
        vec![("rigid".into(), SiteValue::Text(view.rigid.to_string()))];
    let mut actions = Vec::new();
    for (i, (ore, _)) in ENRICH_ORES.iter().enumerate() {
        let queued = view.queue.filter(|q| usize::from(q.0) == i);
        if view.queue.is_some() && queued.is_none() {
            continue;
        }
        if let Some((_, n)) = queued {
            rows.push(("ore".into(), SiteValue::Item((*ore).to_owned())));
            rows.push(("ore_count".into(), SiteValue::Text(n.to_string())));
            actions.push(action("ore_back", ENRICH_ID, "withdraw", ""));
        }
        actions.push(action(format!("put:{ore}:1"), "", "", ""));
        actions.push(action(format!("put:{ore}:8"), "", "", ""));
    }
    SitePage {
        kind: "enrich".into(),
        rows,
        actions,
    }
}
