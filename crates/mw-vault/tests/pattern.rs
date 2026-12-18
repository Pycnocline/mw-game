mod common;

use common::*;
use mw_vault::card::{Amount, CardBook, CardKind};
use mw_vault::feed::{assign_tanks, can_push, FeedMode, FeedPort, PushBlock, Tank};
use mw_vault::media::Medium;
use mw_vault::pattern::{Draft, DraftError, Recipe, RecipeOut, RecipeSlot};
use mw_vault::plan::{expand, FirstMaker};

const BINDER: (Medium, u32) = (ITEM, 20);
const RESIN: (Medium, u32) = (ITEM, 21);
const GLUE: (Medium, u32) = (ITEM, 22);
const COMPOSITE: u32 = 30;

fn composite() -> Recipe {
    Recipe {
        kind: CardKind::Assembly,
        inputs: vec![
            RecipeSlot {
                options: vec![RESIN, GLUE],
                qty: 1,
            },
            RecipeSlot {
                options: vec![(ITEM, PLATE)],
                qty: 2,
            },
        ],
        outputs: vec![RecipeOut {
            amount: Amount::item(COMPOSITE, 1),
            chance: 100,
        }],
        duration_ms: 1_000,
    }
}

#[test]
fn substitute_inputs_default_to_the_largest_stock_but_must_be_confirmed() {
    let stock = |m, k| match (m, k) {
        (ITEM, 21) => 40,
        (ITEM, 22) => 5,
        _ => 0,
    };
    let mut draft = Draft::from_recipe(&composite(), &stock, vec![]).unwrap();
    assert_eq!(draft.slots[0].suggested, RESIN);
    assert!(draft.slots[0].needs_choice());
    let mut blanks = 3;
    assert_eq!(
        draft.confirm(1, 0, &mut blanks).unwrap_err(),
        DraftError::UnchosenSlot(0)
    );
    assert_eq!(blanks, 3, "a refused card costs nothing");
    draft.choose(0, GLUE).unwrap();
    assert_eq!(draft.choose(0, BINDER), Err(DraftError::BadChoice));
    let card = draft.confirm(1, 0, &mut blanks).unwrap();
    assert_eq!(blanks, 2);
    assert_eq!(
        (card.inputs[0].key, card.inputs[1].qty),
        (22, 2),
        "only glue is recorded"
    );
}

#[test]
fn a_card_without_an_executor_is_written_but_never_planned_until_bound() {
    let recipe = Recipe {
        kind: CardKind::Process,
        inputs: vec![RecipeSlot {
            options: vec![(ITEM, INGOT)],
            qty: 1,
        }],
        outputs: vec![RecipeOut {
            amount: Amount::item(PLATE, 1),
            chance: 100,
        }],
        duration_ms: 2_000,
    };
    let draft = Draft::from_recipe(&recipe, &|_, _| 0, vec![]).unwrap();
    let mut blanks = 1;
    let card = draft.confirm(5, 0, &mut blanks).unwrap();
    assert_eq!(card.machine, None);
    let mut book = CardBook::new();
    book.add(card);
    let have = stock(&[(INGOT, 10)]);
    let plan = expand(&book, &have, &[req(PLATE, 3)], &FirstMaker);
    assert_eq!(
        plan.missing[&(ITEM, PLATE)],
        3,
        "a gap, not a batch that never returns"
    );
    assert!(plan.steps.is_empty());
    // A press with a feed port joins the network and the card binds to it.
    assert!(book.bind(5, 100));
    let plan = expand(&book, &have, &[req(PLATE, 3)], &FirstMaker);
    assert!(plan.confirmable() && plan.steps[0].batches == 3);
}

#[test]
fn chance_byproducts_are_hints_and_cannot_be_the_primary_output() {
    let recipe = Recipe {
        kind: CardKind::Process,
        inputs: vec![RecipeSlot {
            options: vec![(ITEM, 40)],
            qty: 1,
        }],
        outputs: vec![
            RecipeOut {
                amount: Amount::item(41, 1),
                chance: 100,
            },
            RecipeOut {
                amount: Amount::item(42, 1),
                chance: 10,
            },
        ],
        duration_ms: 1_000,
    };
    let mut draft = Draft::from_recipe(&recipe, &|_, _| 0, vec![7]).unwrap();
    assert_eq!(draft.set_primary(1), Err(DraftError::ProbabilisticPrimary));
    assert!(draft.set_executor(7) && !draft.set_executor(8));
    let mut blanks = 1;
    let card = draft.confirm(1, 0, &mut blanks).unwrap();
    assert_eq!(card.outputs.len(), 1);
    assert_eq!((card.maybe[0].0.key, card.maybe[0].1), (42, 10));
    let mut book = CardBook::new();
    book.add(card);
    let plan = expand(&book, &stock(&[(40, 100)]), &[req(41, 10)], &FirstMaker);
    assert_eq!(plan.steps[0].batches, 10);
    assert!(
        plan.used.keys().all(|k| k.1 != 42),
        "no impurity is ever demanded"
    );
    let only_maybe = Recipe {
        outputs: vec![recipe.outputs[1]],
        ..recipe
    };
    assert_eq!(
        Draft::from_recipe(&only_maybe, &|_, _| 0, vec![]).unwrap_err(),
        DraftError::NoPrimary
    );
}

fn tank(id: u32, fluid: Option<u32>, amount: u64, capacity: u64) -> Tank {
    Tank {
        id,
        capacity,
        fluid,
        amount,
    }
}

#[test]
fn a_batch_is_pushed_whole_or_not_at_all() {
    // 8,000 ml input tank with 6,500 ml water; the batch needs 2,000 ml water and 1 powder.
    let batch = [Amount::fluid(9, 2_000), Amount::item(50, 1)];
    let full = [tank(1, Some(9), 6_500, 8_000)];
    assert_eq!(
        can_push(&batch, &full, &|_| 10),
        Err(PushBlock::TankSpace { short: 500 })
    );
    let drained = [tank(1, Some(9), 5_500, 8_000)];
    assert_eq!(can_push(&batch, &drained, &|_| 10), Ok(()));
    assert!(
        can_push(&batch, &drained, &|_| 0).is_err(),
        "no room for the powder either"
    );
}

#[test]
fn tanks_follow_the_fixed_order_and_name_what_blocks_them() {
    let inputs = [Amount::fluid(1, 1_000), Amount::fluid(2, 2_000)];
    let empty = [tank(1, None, 0, 4_000), tank(2, None, 0, 4_000)];
    assert_eq!(
        assign_tanks(&empty, &inputs).unwrap(),
        vec![(1, 1, 1_000), (2, 2, 2_000)]
    );
    let residue = [tank(1, Some(1), 200, 4_000), tank(2, Some(2), 3_000, 4_000)];
    assert_eq!(
        assign_tanks(&residue, &inputs[..1]).unwrap(),
        vec![(1, 1, 1_000)]
    );
    let oil = [tank(1, Some(7), 200, 4_000), tank(2, Some(2), 3_000, 4_000)];
    assert_eq!(
        assign_tanks(&oil, &inputs[..1]),
        Err(PushBlock::NoTank {
            fluid: 1,
            blocker: Some((1, 7))
        })
    );
}

#[test]
fn a_feed_port_holds_eight_cards_and_warns_about_mixing() {
    let mut p = FeedPort::default();
    for c in 1..=8 {
        assert!(p.install(c));
    }
    assert!(!p.install(9) && !p.install(3));
    assert!(p.remove(4) && !p.remove(4));
    assert!(!p.mix_risk());
    p.mode = FeedMode::Continuous;
    assert!(p.mix_risk());
}
