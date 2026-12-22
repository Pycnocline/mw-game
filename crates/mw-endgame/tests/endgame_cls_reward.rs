//! 终局奖励组玩法验收：读分片、驱动公开接口。期望值由登记册说明列与设计篇手工推导。

use mw_endgame::archive::Collector;
use mw_endgame::catalyst::Forge as CatalystForge;
use mw_endgame::endgame_cls_reward::*;
use mw_endgame::resolver::{Intake, Resolver, Rings, SampleKind, Yield};
use mw_endgame::star_core::Perks;
use mw_endgame::star_forge::{Bay, Forge, Recipe};
use mw_endgame::vault_tower::Tower;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "endgame-cls-reward";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 11);
    // 代码里的标识与分片一一对应。
    let mut coded: BTreeSet<String> = Structure::ALL
        .iter()
        .map(|s| s.blueprint_id().to_owned())
        .collect();
    coded.extend(Structure::ALL.iter().map(|s| s.medal().id().to_owned()));
    coded.insert(Medal::Primal.id().to_owned());
    assert_eq!(coded, want);
}

#[test]
fn provisional_flags_follow_the_description_column() {
    for s in Structure::ALL {
        assert!(!entry(s.blueprint_id())["provisional"].as_bool().unwrap());
        assert!(entry(s.medal().id())["provisional"].as_bool().unwrap());
    }
    assert!(!entry("base:primal_medal")["provisional"].as_bool().unwrap());
    assert_eq!(entry("base:medal_vault")["fields"]["stat_bonus"], false);
}

#[test]
fn blueprint_lists_only_what_is_short_sorted_by_key() {
    let bp = Blueprint {
        structure: Structure::Resolver,
        needs: vec![(9, 10), (2, 4), (5, 3)],
    };
    // 键 9 缺 3，键 2 刚好够，键 5 一件没有。
    let have = |k: u32| match k {
        9 => 7,
        2 => 4,
        _ => 0,
    };
    assert_eq!(bp.missing(have), vec![(5, 3), (9, 3)]);
    assert!(bp.missing(|_| 100).is_empty());
}

#[test]
fn resolver_medal_comes_with_the_first_batch_only() {
    let kind = SampleKind {
        item: 1,
        level: 3,
        yields: vec![Yield { item: 9, full: 10 }],
    };
    let mut r = Resolver::new(Rings::new(1, 0, 0).unwrap(), 3, kind);
    let intake = Intake {
        samples: 1,
        working_ml: 100_000,
        out_space_ml: 80_000,
    };
    let mut medals = Medals::new();
    r.start(&intake).unwrap();
    let (_, batch) = r.advance(599_999, true);
    assert!(batch.is_none());
    let (_, batch) = r.advance(1, true);
    let batch = batch.unwrap();
    assert_eq!(medals.observe_resolver(&batch), Some(Medal::Resolver));
    assert_eq!(medals.observe_resolver(&batch), None);
}

#[test]
fn star_forge_medal_needs_a_finished_smelt_batch() {
    let mut f = Forge::new(&[Bay::Smelt]);
    let mut medals = Medals::new();
    f.core.feed(1_000);
    f.core.ignite(1, &Perks::default()).unwrap();
    // 档 1 核温 5,000 + 2,000 = 7,000，配方温度 7,000 刚好能开。
    assert!(f.order(
        0,
        1,
        Recipe {
            temp: 7_000,
            time_ms: 1_000
        }
    ));
    f.advance(999);
    assert_eq!(medals.observe_star_forge(&f), None);
    f.advance(1);
    assert_eq!(medals.observe_star_forge(&f), Some(Medal::StarForge));
    assert_eq!(medals.observe_star_forge(&f), None);
}

#[test]
fn catalyst_medal_waits_for_all_residue_to_be_regenerated() {
    let mut f = CatalystForge::new(1, 1, 10_000, 1_000_000);
    let mut medals = Medals::new();
    f.waiting = 1;
    f.advance(20_000);
    assert_eq!((f.done, f.residue_ml), (1, 900));
    assert_eq!(medals.observe_catalyst(&f), None);
    // 再生槽一台每秒 100 毫升，900 毫升要 9 秒。
    f.advance(8_999);
    assert_eq!(medals.observe_catalyst(&f), None);
    f.advance(1);
    assert_eq!(f.residue_ml, 0);
    assert_eq!(medals.observe_catalyst(&f), Some(Medal::CatalystForge));
}

#[test]
fn vault_medal_when_the_first_layer_is_full() {
    // 一层容量 1,000,000,000 单位；每秒 1,000,000,000 单位输入，恰好 1 秒存满。
    let mut t = Tower::new(1, 0);
    let mut medals = Medals::new();
    t.step(999, 1_000_000_000, 0);
    assert_eq!(medals.observe_tower(&t), None);
    t.step(1, 1_000_000_000, 0);
    assert_eq!(t.stored_units(), 1_000_000_000);
    assert_eq!(medals.observe_tower(&t), Some(Medal::Vault));
}

#[test]
fn particle_medal_after_the_first_300_seconds() {
    let mut c = Collector::new(1);
    let mut medals = Medals::new();
    assert_eq!(medals.advance_collector(&mut c, 299_999, true), 0);
    assert!(!medals.has(Medal::ParticleArray));
    assert_eq!(medals.advance_collector(&mut c, 1, true), 1);
    assert!(medals.has(Medal::ParticleArray));
}

#[test]
fn primal_medal_once_and_save_round_trips() {
    let mut medals = Medals::new();
    assert_eq!(medals.observe_primal_order(), Some(Medal::Primal));
    assert_eq!(medals.observe_primal_order(), None);
    let saved = medals.awarded();
    let mut loaded = Medals::new();
    loaded.load(&saved);
    assert_eq!(loaded, medals);
    assert_eq!(loaded.observe_primal_order(), None);
}
