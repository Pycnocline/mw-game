//! 蜂箱站点页：木蜂箱（蜂框）与工业蜂场（模块、供电）。
//!
//! 蜂巢等产物进出货盘，页面的通用取出按钮拿走；工业蜂场从电网取电。
//! 装蜂框、模块和诱变剂从背包扣物品；卸下的模块经出货盘拿回，蜂框卸下即报废。
//! 取蜂和放蜂按钮只给键，客户端经工厂动作搬个体。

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

/// 放入按钮由客户端走工厂的放入命令：从背包扣一件交给站点。
fn put(item: &str) -> SiteAction {
    SiteAction {
        key: format!("put:{item}:1").into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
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
        rows.push(("hive_mutagen".into(), text(v.apiary.mutagen)));
        actions.push(put("mutagen"));
        for m in MODULES {
            if v.apiary
                .modules
                .contains(&format!("base:apiary_module_{m}"))
            {
                actions.push(act(
                    format!("hive_remove_module_{m}"),
                    "apiary",
                    format!("module remove {m}"),
                ));
            } else {
                actions.push(put(&format!("apiary_module_{m}")));
            }
        }
    } else {
        actions.push(act("hive_breed".into(), "breed", ""));
        for f in FRAMES {
            if v.frames.contains(&format!("base:hive_frame_{f}")) {
                actions.push(act(
                    format!("hive_remove_frame_{f}"),
                    "frame",
                    format!("remove {f}"),
                ));
            } else {
                actions.push(put(&format!("hive_frame_{f}")));
            }
        }
    }
    // 放取个体要动背包，由客户端处理，不走站点命令。
    for key in [
        "specimen_queen",
        "specimen_drone",
        "specimen_take_queen",
        "specimen_take_drone",
    ] {
        actions.push(SiteAction {
            key: key.into(),
            target: "".into(),
            op: "".into(),
            args: "".into(),
        });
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
