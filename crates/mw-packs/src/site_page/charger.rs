//! 充谐台站点页：台上四种基谐各有多少。取谐和装棒头是拿在手里右键，页面上没有按钮。

use super::{SitePage, SiteValue};
use mw_mod_magic::{ChargerView, CHARGER_CAP};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, World};

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<ChargerView>>()?;
    let view = views.get(&BlockPos::new(x, y, z))?;
    let rows = ["charge_rigid", "charge_flow", "charge_heat", "charge_decay"]
        .into_iter()
        .zip(view.stock)
        .map(|(key, n)| (key.into(), SiteValue::Text(format!("{n} / {CHARGER_CAP}"))))
        .collect();
    Some(SitePage {
        kind: "charger".into(),
        rows,
        actions: Vec::new(),
    })
}
