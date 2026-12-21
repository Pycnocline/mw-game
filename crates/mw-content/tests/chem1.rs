//! First chemistry step: pump, electrolyzer and still, from `data/chem1.json`.
use mw_content::default_items;
use mw_content::Content;
use mw_world::{BlockDef, BlockRegistry, Registry};

const NAMES: [&str; 5] = [
    "base:water_pump_t1",
    "base:electrolyzer_t1",
    "base:still_t1",
    "base:fractionator_t2",
    "base:fractionator_t3",
];

fn setup() -> (Content, Registry) {
    let (items, recipes) = default_items().unwrap();
    let mut reg = Registry::new();
    for (i, n) in NAMES.iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    (Content::load_chem(&items, &recipes, &reg).unwrap(), reg)
}

fn sum(v: &[(u32, u32)]) -> u32 {
    v.iter().map(|x| x.1).sum()
}

#[test]
fn every_fluid_recipe_conserves_volume() {
    let (c, reg) = setup();
    for n in NAMES {
        for r in c.recipes_for(reg.lookup(n).unwrap()) {
            let f = &r.fluids;
            if !f.inputs.is_empty() {
                // 蒸馏水是唯一登记了损耗的配方：每 1000 毫升水蒸发 100 毫升，单列在分片里。
                let evaporated = match c.fluid_id("distilled_water") {
                    Some(d) if f.outputs.iter().any(|o| o.0 == d) => 100,
                    _ => 0,
                };
                assert_eq!(
                    sum(&f.inputs),
                    sum(&f.outputs) + evaporated,
                    "{n} recipe {}",
                    r.id
                );
            }
        }
    }
}

#[test]
fn the_small_still_takes_one_cut_and_the_electrolyzer_makes_two_gases() {
    let (c, reg) = setup();
    let still = reg.lookup("base:still_t1").unwrap();
    let r = c.recipes_for(still)[0].clone();
    // 一层的小釜只取第一种馏分，其余合成塔底残油：100 + 900。
    assert_eq!(
        r.fluids.outputs,
        vec![
            (c.fluid_id("light_gas").unwrap(), 100),
            (c.fluid_id("residue_k1").unwrap(), 900)
        ]
    );
    assert_eq!(
        r.fluids.inputs,
        vec![(c.fluid_id("crude_oil").unwrap(), 1000)]
    );
    let e = reg.lookup("base:electrolyzer_t1").unwrap();
    let r = c.recipes_for(e)[0].clone();
    assert_eq!(
        r.fluids.outputs,
        vec![
            (c.fluid_id("hydrogen").unwrap(), 800),
            (c.fluid_id("oxygen").unwrap(), 200)
        ]
    );
    // Power is whole: 80 units over 4 s is 20 units per second.
    assert_eq!(r.modes[0].power, 20);
}

#[test]
fn a_three_layer_tower_leaves_residue_that_a_five_layer_tower_splits() {
    let (c, reg) = setup();
    let id = |k: &str| c.fluid_id(k).unwrap();
    let t2 = c.recipes_for(reg.lookup("base:fractionator_t2").unwrap())[0].clone();
    assert_eq!(
        t2.fluids.outputs,
        vec![
            (id("light_gas"), 100),
            (id("naphtha"), 300),
            (id("light_oil"), 250),
            (id("residue_k3"), 350)
        ]
    );
    let t3 = c.recipes_for(reg.lookup("base:fractionator_t3").unwrap())[0].clone();
    assert_eq!(t3.fluids.inputs, vec![(id("residue_k3"), 350)]);
    assert_eq!(
        t3.fluids.outputs,
        vec![(id("heavy_oil"), 250), (id("bitumen"), 100)]
    );
}
