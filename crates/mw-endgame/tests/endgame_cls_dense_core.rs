//! 致密核组玩法验收：读分片，驱动压缩机、图鉴与 `endgame_cls_dense_core`。
//! 期望值取自终局 05 设计样例与登记册说明列，手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_endgame::archive::{Atlas, Compressor, Missing};
use mw_endgame::endgame_cls_dense_core::*;
use serde_json::json;

const GROUP: &str = "endgame-cls-dense-core";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/endgame-cls-dense-core/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(s: &'a Shard, id: &str) -> &'a mw_content::ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 13);
    assert!(s.entries.iter().all(|e| e.provisional && e.tier.is_none()));
}

#[test]
fn targets_and_families_follow_register_text() {
    let s = shard();
    // 说明列：族与目标份数。
    let table = [
        ("iron", "base_metal", 10_000u64),
        ("copper", "base_metal", 10_000),
        ("tin", "base_metal", 10_000),
        ("zinc", "base_metal", 10_000),
        ("lead", "base_metal", 10_000),
        ("nickel", "base_metal", 10_000),
        ("gold", "rare_metal", 2_000),
        ("quartz", "crystal", 5_000),
        ("red_crystal", "crystal", 5_000),
        ("basalt", "mineral", 5_000),
        ("sulfur", "mineral", 5_000),
        ("resin", "polymer", 5_000),
        ("coal", "energy", 10_000),
    ];
    for (name, family, target) in table {
        let e = entry(&s, &format!("base:dense_core_{name}"));
        assert_eq!(e.fields["family"], json!(family), "{name}");
        assert_eq!(e.fields["target"], json!(target), "{name}");
        // 配方：压缩机每秒吸收 100 份，独占时 target / 100 秒。
        let r = &e.fields["recipes"][0];
        assert_eq!(r["machine"], json!("base:dense_compressor"));
        assert_eq!(r["ms"], json!(target / 100 * 1000));
        assert_eq!(solo_ms(target), target / 100 * 1000);
    }
    // 提议 B 的合计 133,000，原目标合计 97,000。
    let sum = |key: &str| -> u64 {
        s.entries
            .iter()
            .map(|e| e.fields[key].as_u64().unwrap())
            .sum()
    };
    assert_eq!(sum("target"), 97_000);
    assert_eq!(sum("target_proposed"), 133_000);
    // 族成员数：6 + 1 + 2 + 2 + 1 + 1 = 13。
    let members: Vec<usize> = Family::ALL.iter().map(|f| f.members()).collect();
    assert_eq!(members, vec![6, 1, 2, 2, 1, 1]);
    for f in Family::ALL {
        let n = s
            .entries
            .iter()
            .filter(|e| e.fields["family"] == json!(f.name()))
            .count();
        assert_eq!(n, f.members());
        let id = s
            .entries
            .iter()
            .find(|e| e.fields["family"] == json!(f.name()))
            .unwrap();
        assert_eq!(id.fields["family_id"], json!(f.id()));
    }
}

#[test]
fn solo_material_makes_a_core_every_100_seconds() {
    // 铁 10,000 份，每秒 100 份：第 100 秒 1 颗；输入 25,000 份时第 100、200 秒各 1 颗，250 秒停在 5,000。
    let mats = materials(&[(1, 10_000, Family::BaseMetal)]);
    let mut c = Compressor::new(mats);
    let mut left = 25_000u32;
    let made = c.advance(250_000, |_| {
        if left > 0 {
            left -= 1;
            true
        } else {
            false
        }
    });
    let times: Vec<u64> = made.iter().map(|m| m.at_ms).collect();
    assert_eq!(times, vec![100_000, 200_000]);
    assert_eq!(c.progress(0), 5_000);
}

#[test]
fn alternating_materials_finish_at_the_documented_times() {
    // 终局 05 交替输入样例：铁、铜各 10,000，同时持续到达，各自每秒 50 份。
    let mats = materials(&[
        (1, 10_000, Family::BaseMetal),
        (2, 10_000, Family::BaseMetal),
    ]);
    let mut c = Compressor::new(mats);
    let made = c.advance(199_990, |_| true);
    assert_eq!(made.len(), 1);
    assert_eq!((made[0].material, made[0].at_ms), (1, 199_990));
    assert_eq!(c.progress(1), 9_999);
    let made = c.advance(10, |_| true);
    assert_eq!((made[0].material, made[0].at_ms), (2, 200_000));
}

#[test]
fn atlas_needs_every_family_for_primal_alloy() {
    let fam: Vec<u16> = Family::ALL.iter().map(|f| f.id()).collect();
    let mut a = Atlas::new(fam);
    for f in &Family::ALL[..5] {
        a.add(f.id());
    }
    // 缺第 6 族（能源物质）1 颗。
    assert_eq!(a.alloy_check(), Err(Missing::Families(vec![6])));
    a.add(Family::Energy.id());
    assert_eq!(a.alloy_check(), Ok(()));
}

#[test]
fn collection_lights_per_material_and_per_family() {
    let s = shard();
    let members: Vec<(u32, Family)> = s
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let id = e.fields["family_id"].as_u64().unwrap();
            (i as u32, Family::ALL[id as usize - 1])
        })
        .collect();
    let mut col = Collection::new(members.clone());
    // 先点亮基础金属 5 颗：未整族。
    for &(k, f) in members.iter().filter(|m| m.1 == Family::BaseMetal).take(5) {
        assert!(col.record(k));
        assert_eq!(f, Family::BaseMetal);
    }
    assert!(!col.family_complete(Family::BaseMetal));
    assert_eq!(col.lit_in(Family::BaseMetal), 5);
    // 重复点亮、未知键都不计。
    assert!(!col.record(members[0].0));
    assert!(!col.record(9_999));
    // 第 6 颗点亮后整族；稀有金属只有 1 颗，点亮即整族。
    let sixth = members
        .iter()
        .filter(|m| m.1 == Family::BaseMetal)
        .nth(5)
        .unwrap()
        .0;
    assert!(col.record(sixth));
    let gold = members.iter().find(|m| m.1 == Family::RareMetal).unwrap().0;
    col.record(gold);
    assert_eq!(
        col.complete_families(),
        vec![Family::BaseMetal, Family::RareMetal]
    );
    assert!(!col.all_lit());
    for &(k, _) in &members {
        col.record(k);
    }
    assert!(col.all_lit());
    assert_eq!(col.complete_families().len(), 6);
}

#[test]
fn unseal_refund_is_half_of_target() {
    assert_eq!(unseal_refund(10_000), 5_000);
    assert_eq!(unseal_refund(2_000), 1_000);
    assert_eq!(unseal_refund(3_001), 1_500);
}
