//! 意图翻译的契约：数值只由这里推出，研究需求能靠基础材料样本凑齐。
use mw_mod_magic::{translate_intent, TeamResearch, RESEARCH_ID, RESEARCH_NEEDS};
use mw_runtime::System;

const SAMPLES: &[&str] = &[
    "stone",
    "cobble",
    "dirt",
    "sand",
    "gravel",
    "clay",
    "glass",
    "brick",
    "coal",
    "charcoal",
    "sulfur",
    "ingot_solder",
    "quartz",
    "ice",
    "log",
    "plank",
    "leaves",
    "sapling",
    "snow",
    "bone",
    "wool",
    "resin",
    "salt",
    "iron_ore",
    "copper_ore",
    "tin_ore",
    "zinc_ore",
    "nickel_ore",
    "iron_ingot",
    "ingot_copper",
    "ingot_tin",
    "ingot_bronze",
    "ingot_brass",
    "ingot_steel",
];

fn run(state: &mut TeamResearch, verb: &str, arg: &str, item: &str) -> Result<Vec<u8>, String> {
    let (_, text) = translate_intent(RESEARCH_ID, verb, arg, |_| Some(item.into()))?;
    state.command(1, text.as_bytes())
}

#[test]
fn register_takes_the_spectrum_from_the_server_table() {
    let (target, text) = translate_intent(RESEARCH_ID, "register", "3", |s| {
        (s == 3).then(|| "stone".into())
    })
    .unwrap();
    assert_eq!(target, RESEARCH_ID);
    assert_eq!(text, "register base:stone rigid 4");
}

#[test]
fn rejects_caller_supplied_values_and_unknown_input() {
    let held = |_| Some("stone".to_owned());
    assert!(translate_intent(RESEARCH_ID, "register", "0 rigid 999", held).is_err());
    assert!(translate_intent(RESEARCH_ID, "unlock", "x\nregister a rigid 9", held).is_err());
    assert!(translate_intent("base:magic_gear", "hit", "999", held).is_err());
    assert!(translate_intent(RESEARCH_ID, "register", "0", |_| None).is_err());
    let odd = |_| Some("wrench".to_owned());
    assert!(translate_intent(RESEARCH_ID, "register", "0", odd).is_err());
}

#[test]
fn every_research_can_be_unlocked_from_base_materials() {
    let mut team = TeamResearch::default();
    for item in SAMPLES {
        let (_, text) =
            translate_intent(RESEARCH_ID, "register", "0", |_| Some((*item).into())).unwrap();
        // 设计上限：每种不超过 3 项，总量不超过 8 谐。
        let counts: Vec<u32> = text
            .split(' ')
            .skip(2)
            .skip(1)
            .step_by(2)
            .map(|n| n.parse().unwrap())
            .collect();
        assert!(
            counts.len() <= 3 && counts.iter().sum::<u32>() <= 8,
            "{item}"
        );
        team.command(1, text.as_bytes()).unwrap();
    }
    for (id, _) in RESEARCH_NEEDS {
        run(&mut team, "unlock", id, "stone").unwrap();
        assert!(team.is_unlocked(id), "{id}");
    }
}
