//! 生质反应釜与祭坛核心的站点页。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_magic::{CoreView, ReactorView, CORE_ID, LIFE_RECIPES};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, World};

/// 放入按钮由客户端走工厂的放入命令，不用站点命令字段。
fn put(item: &str, n: u32) -> SiteAction {
    SiteAction {
        key: format!("put:{item}:{n}").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let pos = BlockPos::new(x, y, z);
    if let Some((_, views)) = sim.snapshot::<SiteViews<ReactorView>>() {
        if let Some(view) = views.get(&pos) {
            return Some(reactor(view));
        }
    }
    let (_, views) = sim.snapshot::<SiteViews<CoreView>>()?;
    views.get(&pos).map(|v| core(v))
}

fn reactor(view: &ReactorView) -> SitePage {
    SitePage {
        kind: "reactor".into(),
        rows: vec![
            ("waste".into(), SiteValue::Text(view.waste.to_string())),
            ("life_ml".into(), SiteValue::Text(view.ml.to_string())),
        ],
        actions: vec![put("organic_waste", 8)],
    }
}

fn core(view: &CoreView) -> SitePage {
    let mut rows = vec![
        (
            "life_ml".into(),
            SiteValue::Text(format!("{} / {}", view.ml, view.cap_ml)),
        ),
        ("life_speed".into(), SiteValue::Text(view.speed.to_string())),
    ];
    if let Some((_, done, need)) = view.job {
        rows.push((
            "life_job".into(),
            SiteValue::Text(format!("{done} / {need}")),
        ));
    }
    let held = view.input.as_ref();
    let count = held.map_or(0, |i| i.1);
    rows.push(("life_input".into(), SiteValue::Text(count.to_string())));
    let mut actions: Vec<_> = LIFE_RECIPES
        .iter()
        .filter(|r| held.is_none_or(|(item, _)| item == r.1))
        .map(|r| put(r.1, 1))
        .collect();
    if let Some((item, _)) = held.filter(|_| view.job.is_none()) {
        actions.extend(
            LIFE_RECIPES
                .iter()
                .filter(|r| r.1 == item)
                .map(|r| SiteAction {
                    key: format!("life_{}", r.0).into(),
                    target: CORE_ID.into(),
                    op: "infuse".into(),
                    args: r.0.into(),
                }),
        );
    }
    SitePage {
        kind: "life_core".into(),
        rows,
        actions,
    }
}
