//! 仪式祭台站点页：储量、法阵、供奉台与仪式按钮。供奉物经背包放入。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{AltarView, ALTAR_ID};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, World};

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<AltarView>>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn page(view: &AltarView) -> SitePage {
    let offered = view.offerings.get("base:herb_bundle").copied().unwrap_or(0);
    let charge = format!("{} / {}", view.cur, view.cap);
    let rows = vec![
        ("altar_charge".into(), SiteValue::Text(charge)),
        (
            "altar_circle".into(),
            SiteValue::Text(view.circle.to_string()),
        ),
        (
            "altar_regen".into(),
            SiteValue::Text(view.regen_per_s.to_string()),
        ),
        ("altar_herbs".into(), SiteValue::Text(offered.to_string())),
        (
            "altar_calm".into(),
            SiteValue::Text(view.calm_left_ms.div_ceil(1000).to_string()),
        ),
        (
            "altar_done".into(),
            SiteValue::Text(view.launched.to_string()),
        ),
    ];
    let act = |key: &'static str, target: &'static str, op: &'static str| SiteAction {
        key: key.into(),
        target: target.into(),
        op: op.into(),
        args: "".into(),
    };
    SitePage {
        kind: "altar".into(),
        rows,
        actions: vec![
            act("put:herb_bundle:1", "", ""),
            act("rite_grow", ALTAR_ID, "grow"),
            act("rite_calm", ALTAR_ID, "calm"),
            act("rite_echo", ALTAR_ID, "echo"),
        ],
    }
}
