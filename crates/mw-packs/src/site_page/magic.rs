//! 魔法站点页：熬釜与药草蒸馏器。原料按钮从背包里放入，成品经出货盘取出。

use super::{SiteAction, SitePage, SiteValue};
use mw_magic::Essence;
use mw_mod_magic::{ArmView, BrewView, DistillView, FurnaceView, ARM_ID, BREW_ID, DISTILL_ID};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, World};
use std::borrow::Cow;

const BASES: [&str; 5] = ["swift", "light", "hardy", "keen", "deft"];
const MODS: [&str; 3] = ["extend", "amplify", "spread"];

type Rows = Vec<(Cow<'static, str>, SiteValue)>;

fn act(
    key: impl Into<Cow<'static, str>>,
    target: &'static str,
    op: &'static str,
    args: &'static str,
) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: target.into(),
        op: op.into(),
        args: args.into(),
    }
}

/// 放入按钮由客户端走工厂的放入命令，不用站点命令字段。
fn put(item: &str, n: u32) -> SiteAction {
    act(format!("put:{item}:{n}"), "", "", "")
}

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let pos = BlockPos::new(x, y, z);
    if let Some((_, views)) = sim.snapshot::<SiteViews<BrewView>>() {
        if let Some(view) = views.get(&pos) {
            return Some(brew(view));
        }
    }
    if let Some((_, views)) = sim.snapshot::<SiteViews<FurnaceView>>() {
        if let Some(view) = views.get(&pos) {
            return Some(furnace(view));
        }
    }
    if let Some((_, views)) = sim.snapshot::<SiteViews<ArmView>>() {
        if let Some(view) = views.get(&pos) {
            return Some(arm(view));
        }
    }
    let (_, views) = sim.snapshot::<SiteViews<DistillView>>()?;
    views.get(&pos).map(|v| still(v))
}

fn brew(view: &BrewView) -> SitePage {
    let base = match view.base {
        Some(id) => {
            let name = id.rsplit('_').next().unwrap_or(id);
            SiteValue::Key(format!("brew_{name}").into())
        }
        None => SiteValue::Key("empty".into()),
    };
    let rows: Rows = vec![
        ("brew_base".into(), base),
        (
            "brew_points".into(),
            SiteValue::Text(format!("{} / 6", view.used)),
        ),
    ];
    let mut actions = Vec::new();
    if view.base.is_none() {
        actions.extend(BASES.iter().map(|b| put(&format!("brew_base_{b}"), 1)));
    } else {
        actions.extend(
            MODS.iter()
                .zip(view.fits)
                .filter(|(_, n)| *n > 0)
                .map(|(m, _)| put(&format!("brew_mod_{m}"), 1)),
        );
        actions.push(act("finish", BREW_ID, "finish", ""));
    }
    SitePage {
        kind: "brew".into(),
        rows,
        actions,
    }
}

fn still(view: &DistillView) -> SitePage {
    let state = if view.left_ms.is_none() {
        "idle"
    } else if view.powered {
        "running"
    } else {
        "stalled"
    };
    let mut rows: Rows = vec![
        ("still".into(), SiteValue::Key(state.into())),
        ("herbs".into(), SiteValue::Text(view.herbs.to_string())),
        (
            "water_ml".into(),
            SiteValue::Text(view.water_ml.to_string()),
        ),
    ];
    if let Some(left) = view.left_ms {
        rows.push((
            "left_s".into(),
            SiteValue::Text(left.div_ceil(1000).to_string()),
        ));
    }
    let power = if view.powered {
        act("power_off", DISTILL_ID, "power", "0")
    } else {
        act("power_on", DISTILL_ID, "power", "1")
    };
    SitePage {
        kind: "distill".into(),
        rows,
        actions: vec![
            put("herb_bundle", 2),
            act("water_100", DISTILL_ID, "water", "100"),
            act("start", DISTILL_ID, "start", ""),
            power,
        ],
    }
}

/// 页面上可直接放入的原料：合起来覆盖全部基础谐质。
const FEED: [&str; 8] = [
    "stone",
    "coal",
    "log",
    "sand",
    "bone",
    "quartz",
    "iron_ore",
    "iron_ingot",
];

fn furnace(view: &FurnaceView) -> SitePage {
    let state = match (view.left_ms, view.waiting) {
        (Some(_), _) if view.powered => "running",
        (Some(_), _) => "no_power",
        (None, Some(_)) => "full",
        (None, None) => "idle",
    };
    let mut rows: Rows = vec![("furnace".into(), SiteValue::Key(state.into()))];
    if let Some((item, n)) = &view.input {
        rows.push(("input_item".into(), SiteValue::Item(item.clone())));
        rows.push(("input_count".into(), SiteValue::Text(n.to_string())));
    }
    if let Some(left) = view.left_ms {
        rows.push((
            "left_s".into(),
            SiteValue::Text(left.div_ceil(1000).to_string()),
        ));
    }
    for e in Essence::ALL {
        if view.tanks[e] > 0 {
            let value = format!("{} {}", e.key(), view.tanks[e]);
            rows.push(("tank".into(), SiteValue::Text(value)));
        }
    }
    SitePage {
        kind: "furnace".into(),
        rows,
        actions: FEED.iter().map(|item| put(item, 1)).collect(),
    }
}

fn arm(view: &ArmView) -> SitePage {
    let recipe = view.recipe.map_or_else(|| "off".to_owned(), str::to_owned);
    let power = if view.powered { "running" } else { "no_power" };
    SitePage {
        kind: "arm".into(),
        rows: vec![
            (
                "arm_recipe".into(),
                SiteValue::Key(format!("arm_{recipe}").into()),
            ),
            ("arm_held".into(), SiteValue::Text(view.held.to_string())),
            ("arm_power".into(), SiteValue::Key(power.into())),
        ],
        actions: vec![act("arm_next", ARM_ID, "next", "")],
    }
}
