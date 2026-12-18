use mw_steward::*;

pub struct Catalog;

impl Recipes for Catalog {
    fn inputs(&self, recipe: &str) -> Option<Vec<String>> {
        let input = match recipe {
            "gear" => "plate",
            "plate" => "ore",
            "ore_r" => "gear",
            _ => return None,
        };
        Some(vec![input.into()])
    }
    fn outputs(&self, recipe: &str) -> Option<Vec<String>> {
        let output = match recipe {
            "gear" => "gear",
            "plate" => "plate",
            "ore_r" => "ore",
            _ => return None,
        };
        Some(vec![output.into()])
    }
}

pub fn rule(id: u32, item: &str, recipe: &str) -> Rule {
    Rule {
        id,
        base: 1,
        owner: 10,
        when: Cond::StockBelow {
            item: item.into(),
            n: 100,
        },
        then: vec![Action::PlaceOrder {
            recipe: recipe.into(),
            qty: 10,
        }],
        daily_budget: 3,
        cooldown_ms: 60_000,
        enabled: true,
    }
}

pub fn draw(seed: &mut u64, n: u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    (*seed >> 16) % n
}
