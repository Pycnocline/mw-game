mod common;
use common::{draw, rule, Catalog};
use mw_steward::*;

fn chain() -> [Rule; 3] {
    let first = rule(1, "gear", "gear");
    let mut second = rule(2, "plate", "plate");
    second.when = Cond::StockBelow {
        item: "plate".into(),
        n: 50,
    };
    let mut third = rule(3, "ore", "ore_r");
    third.when = Cond::StockBelow {
        item: "ore".into(),
        n: 10,
    };
    [first, second, third]
}

#[test]
fn legal_chain_then_directed_cycle_from_smallest_id() {
    let rules = chain();
    for i in 0..2 {
        validate(&rules[..i], &rules[i], &Catalog).unwrap();
    }
    assert_eq!(
        validate(&rules[..2], &rules[2], &Catalog),
        Err(RuleError::Cycle(vec![1, 2, 3]))
    );
    let [mut first, mut second, mut third] = rules;
    first.id = 5;
    second.id = 3;
    third.id = 1;
    assert_eq!(
        Engine::try_new(vec![second, third, first], &Catalog),
        Err(RuleError::Cycle(vec![1, 5, 3]))
    );
}

#[test]
fn self_edges_ignored_and_bases_independent() {
    let [a, b, mut c] = chain();
    let mut fourth = rule(4, "gear", "gear");
    fourth.when = Cond::StockBelow {
        item: "gear".into(),
        n: 10,
    };
    let chain = [a, b];
    validate(&chain, &fourth, &Catalog).unwrap();
    validate(&[], &rule(5, "plate", "gear"), &Catalog).unwrap();
    c.base = 2;
    validate(&chain, &c, &Catalog).unwrap();
}

#[test]
fn outputs_trigger_upper_threshold_and_all_actions_count() {
    let mut a = rule(12, "gear", "ore_r");
    a.when = Cond::StockAbove {
        item: "gear".into(),
        n: 0,
    };
    let mut b = rule(8, "gear", "plate");
    b.then.extend([
        Action::Notify,
        Action::PlaceOrder {
            recipe: "gear".into(),
            qty: 1,
        },
    ]);
    assert_eq!(
        validate(&[a], &b, &Catalog),
        Err(RuleError::Cycle(vec![8, 12]))
    );
}

#[test]
fn enforce_limits_unknown_recipe_and_unique_ids() {
    use RuleError::*;
    let rules: Vec<_> = (0..16).map(|i| rule(i, "gear", "gear")).collect();
    Engine::try_new(rules.clone(), &Catalog).unwrap();
    let r = rule(16, "gear", "gear");
    assert_eq!(validate(&rules, &r, &Catalog), Err(TooMany));
    validate(
        &rules,
        &Rule {
            base: 2,
            ..r.clone()
        },
        &Catalog,
    )
    .unwrap();
    assert_eq!(validate(&rules, &rules[0], &Catalog), Err(DuplicateId));
    let invalid = |r: Rule| validate(&[], &r, &Catalog).unwrap_err();
    assert_eq!(
        invalid(Rule {
            cooldown_ms: 59_999,
            ..r.clone()
        }),
        BadCooldown
    );
    assert_eq!(
        invalid(Rule {
            daily_budget: 0,
            ..r.clone()
        }),
        BadBudget
    );
    assert_eq!(
        invalid(Rule {
            then: vec![],
            ..r.clone()
        }),
        NoActions
    );
    assert_eq!(
        invalid(Rule {
            then: vec![Action::Notify; 4],
            ..r
        }),
        TooManyActions
    );
    assert_eq!(invalid(rule(1, "gear", "x")), UnknownRecipe("x".into()));
}

fn edges(rules: &[Rule]) -> Vec<Vec<bool>> {
    let n = rules.len();
    let mut linked = vec![vec![false; n]; n];
    for (i, a) in rules.iter().enumerate() {
        for (j, b) in rules.iter().enumerate() {
            if i == j || a.base != b.base {
                continue;
            }
            let Action::PlaceOrder { recipe, .. } = &a.then[0] else {
                unreachable!()
            };
            linked[i][j] = match &b.when {
                Cond::StockBelow { item, .. } => Catalog.inputs(recipe).unwrap().contains(item),
                Cond::StockAbove { item, .. } => Catalog.outputs(recipe).unwrap().contains(item),
                _ => false,
            };
        }
    }
    linked
}

fn cyclic(mut paths: Vec<Vec<bool>>) -> bool {
    for k in 0..paths.len() {
        let outgoing = paths[k].clone();
        for row in paths.iter_mut().filter(|row| row[k]) {
            for (v, &reachable) in row.iter_mut().zip(&outgoing) {
                *v |= reachable;
            }
        }
    }
    paths.iter().enumerate().any(|(i, row)| row[i])
}

#[test]
fn incremental_validation_matches_transitive_closure() {
    let mut seed = 4115;
    let mut rejected = 0;
    for _ in 0..200 {
        let mut accepted = Vec::new();
        for id in 1..=16 {
            let item = ["gear", "plate", "ore"][draw(&mut seed, 3) as usize];
            let recipe = ["gear", "plate", "ore_r"][draw(&mut seed, 3) as usize];
            let mut next = rule(id, item, recipe);
            next.base = draw(&mut seed, 2) as u32;
            if draw(&mut seed, 2) == 1 {
                next.when = Cond::StockAbove {
                    item: item.into(),
                    n: 10,
                };
            }
            let result = validate(&accepted, &next, &Catalog);
            accepted.push(next);
            let graph = edges(&accepted);
            if cyclic(graph.clone()) {
                let Err(RuleError::Cycle(path)) = result else {
                    panic!("missing cycle")
                };
                assert!(path.len() >= 2);
                assert_eq!(path.first(), path.iter().min());
                let index = |id| accepted.iter().position(|r| r.id == id).unwrap();
                for (&a, &b) in path.iter().zip(path.iter().cycle().skip(1)) {
                    assert!(graph[index(a)][index(b)]);
                }
                accepted.pop();
                rejected += 1;
            } else {
                result.unwrap();
            }
        }
    }
    assert!(rejected > 100);
}
