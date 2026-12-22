//! 蜂箱站点页：木蜂箱（蜂框）与工业蜂场（模块、供电）。
//!
//! 蜂巢等产物进出货盘，页面的通用取出按钮拿走；工业蜂场从电网取电。
//! 站点命令带不了个体数据，所以不给取蜂和放蜂的按钮。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_husbandry::{ApiarySnapshot, HusbandrySnapshot, APIARY_SITES_ID};
use mw_runtime::{BlockPos, World};
use std::borrow::Cow;

type Rows = Vec<(Cow<'static, str>, SiteValue)>;

const FRAMES: [&str; 6] = ["life", "yield", "mutate", "stable", "humid", "climate"];
const MODULES: [&str; 4] = ["mutate", "stable", "pollinate", "sieve"];

pub(super) fn describe(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<ApiarySnapshot>()?;
    views.get(&BlockPos::new(x, y, z)).map(|v| page(v))
}

fn act(key: String, op: &'static str, args: impl Into<Cow<'static, str>>) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: APIARY_SITES_ID.into(),
        op: op.into(),
        args: args.into(),
    }
}

fn text(v: impl ToString) -> SiteValue {
    SiteValue::Text(v.to_string())
}

fn list(items: Vec<String>) -> SiteValue {
    if items.is_empty() {
        SiteValue::Key("empty".into())
    } else {
        SiteValue::Text(items.join("，"))
    }
}

fn page(v: &HusbandrySnapshot) -> SitePage {
    let outputs = v
        .outputs
        .iter()
        .map(|(id, n)| format!("{id} ×{n}"))
        .collect();
    let (life, offspring) = if v.industrial {
        (v.apiary.life, v.apiary.offspring)
    } else {
        (v.life, v.offspring.len())
    };
    let mut rows: Rows = vec![
        ("hive_life".into(), text(life)),
        ("hive_offspring".into(), text(offspring)),
        ("hive_free".into(), text(v.free)),
        ("hive_outputs".into(), list(outputs)),
    ];
    let mut actions = Vec::new();
    if v.industrial {
        rows.push((
            "hive_power".into(),
            text(format!("{} / {}", v.apiary.power, v.apiary.need_w)),
        ));
        actions.push(act("hive_breed".into(), "apiary", "breed"));
        for m in MODULES {
            let id = format!("base:apiary_module_{m}");
            let (verb, op) = if v.apiary.modules.contains(&id) {
                ("remove", "remove")
            } else {
                ("add", "add")
            };
            actions.push(act(
                format!("hive_{verb}_module_{m}"),
                "apiary",
                format!("module {op} {m}"),
            ));
        }
    } else {
        actions.push(act("hive_breed".into(), "breed", ""));
        for f in FRAMES {
            let id = format!("base:hive_frame_{f}");
            let verb = if v.frames.contains(&id) {
                "remove"
            } else {
                "add"
            };
            actions.push(act(
                format!("hive_{verb}_frame_{f}"),
                "frame",
                format!("{verb} {f}"),
            ));
        }
    }
    SitePage {
        kind: if v.industrial {
            "apiary_industrial".into()
        } else {
            "apiary_wood".into()
        },
        rows,
        actions,
    }
}
