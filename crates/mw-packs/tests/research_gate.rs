//! 放置前置条件与研究页对得上：只用基础材料样本、只按研究页给出的解锁按钮，
//! 就能把解锁表里的每一项都放得下去。
#![cfg(feature = "magic")]

use mw_mod_magic::{TeamResearch, RESEARCH_ID, UNLOCKS};
use mw_packs::{base_material_items, describe_site, pack_sites, translate_intent};
use mw_runtime::action::PlaceGate;
use mw_runtime::{RawCmd, World, WorldConfig};

fn send(sim: &mut World, op: u64, target: &str, text: &str) {
    sim.submit(RawCmd {
        player: 1,
        op,
        expected_revision: sim.revision(target).unwrap(),
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

fn intent(sim: &mut World, op: u64, verb: &str, arg: &str, item: &str) {
    let (target, text) =
        translate_intent(RESEARCH_ID, verb, arg, |_| Some(item.to_owned())).unwrap();
    send(sim, op, target, &text);
}

#[test]
fn every_gated_block_can_be_unlocked_through_the_research_page() {
    let mut sim = pack_sites().modules.build(WorldConfig::default()).unwrap();
    send(&mut sim, 1, "base:research_desk_site", "place 1 2 3");
    let gated: Vec<&str> = UNLOCKS
        .iter()
        .flat_map(|(_, ids)| ids.iter().copied())
        .collect();
    let blocked = |sim: &World, id: &str| {
        let (_, team) = sim.snapshot::<TeamResearch>().unwrap();
        team.blocked(1, id).is_some()
    };
    assert!(gated.iter().all(|id| blocked(&sim, id)));

    let mut op = 1;
    for item in base_material_items() {
        op += 1;
        intent(&mut sim, op, "register", "0", item);
    }
    loop {
        let page = describe_site(&sim, [1, 2, 3]).unwrap();
        let Some(id) = page
            .actions
            .iter()
            .find_map(|a| a.key.strip_prefix("unlock:"))
        else {
            break;
        };
        op += 1;
        intent(&mut sim, op, "unlock", id, "stone");
    }
    let left: Vec<&&str> = gated.iter().filter(|id| blocked(&sim, id)).collect();
    assert!(left.is_empty(), "仍放不下：{left:?}");
}
