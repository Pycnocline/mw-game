//! 停工诊断：每一种状态各一例。

use mw_machine::{Diagnosis, Inventory, Machine, Mode, Plant, Recipe, Resource, Shortfall};
use mw_power::{FlowAllocator, Grid, GridSpec, Port};

const ORE: u32 = 1;
const COAL: u32 = 2;
const PLATE: u32 = 3;

fn recipe(id: u32, inputs: Vec<(u32, u32)>) -> Recipe {
    Recipe {
        id,
        min_tier: 0,
        inputs,
        outputs: vec![(PLATE, 1)],
        modes: vec![Mode {
            duration_ms: 1_000,
            power: 10,
        }],
        fluids: Default::default(),
    }
}

fn machine() -> Machine {
    let port = Port {
        node: 0,
        tier: 0,
        width: 1,
        seq: 0,
    };
    Machine::new(0, 1, port, Inventory::new(64), Inventory::new(2))
}

fn short(item: u32, have: u32, need: u32) -> Shortfall {
    Shortfall {
        what: Resource::Item(item),
        have,
        need,
    }
}

#[test]
fn empty_machine_with_several_recipes_has_no_recipe() {
    let recipes = [recipe(1, vec![(ORE, 2)]), recipe(2, vec![(COAL, 1)])];
    assert_eq!(machine().diagnose(&recipes), Diagnosis::NoRecipe);
}

#[test]
fn single_recipe_machine_names_what_is_missing() {
    let recipes = [recipe(1, vec![(ORE, 2), (COAL, 1)])];
    assert_eq!(
        machine().diagnose(&recipes),
        Diagnosis::Missing(vec![short(ORE, 0, 2), short(COAL, 0, 1)])
    );
}

#[test]
fn partial_stock_picks_the_closest_recipe() {
    let recipes = [
        recipe(1, vec![(ORE, 4)]),
        recipe(2, vec![(ORE, 2), (COAL, 1)]),
    ];
    let mut m = machine();
    m.input.insert(ORE, 2);
    assert_eq!(
        m.diagnose(&recipes),
        Diagnosis::Missing(vec![short(ORE, 2, 4)])
    );
    m.set_recipe_choice(Some(2));
    assert_eq!(
        m.diagnose(&recipes),
        Diagnosis::Missing(vec![short(COAL, 0, 1)])
    );
}

#[test]
fn tier_output_and_power_stops() {
    let mut high = recipe(1, vec![(ORE, 1)]);
    high.min_tier = 3;
    let mut m = machine();
    m.input.insert(ORE, 4);
    m.set_order(high, 1, 0).unwrap();
    assert_eq!(m.diagnose(&[]), Diagnosis::TierTooLow);

    m.set_order(recipe(1, vec![(ORE, 1)]), 4, 0).unwrap();
    assert_eq!(m.diagnose(&[]), Diagnosis::Running);
    m.output.insert(PLATE, u32::MAX);
    assert_eq!(m.diagnose(&[]), Diagnosis::OutputBlocked(PLATE));

    let mut plant = Plant::new(Grid::new(GridSpec::default()), Box::new(FlowAllocator));
    let mut idle = machine();
    idle.input.insert(ORE, 1);
    idle.set_order(recipe(1, vec![(ORE, 1)]), 1, 0).unwrap();
    let id = plant.add_machine(idle);
    plant.advance_to(1_000).unwrap();
    let got = plant.machine(id).diagnose(&[]);
    assert!(matches!(got, Diagnosis::NoPower(_)), "{got:?}");
}
