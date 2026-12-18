use mw_genome::{Climate, Gene, Genome, MutationTable, Schema, SiteView};
pub struct Site;
impl SiteView for Site {
    fn climate(&self) -> Climate {
        Climate { temp: 2, humid: 1 }
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "plain"
    }
}
pub fn bees() -> (Schema, MutationTable, Genome, Genome) {
    let s = Schema::from_json(include_str!("../fixtures/schema.json")).unwrap();
    let t = MutationTable::from_json(&s, include_str!("../fixtures/rows.json")).unwrap();
    let mother = Genome {
        genes: vec![
            Gene::pure(0),
            Gene {
                first: 2,
                second: 1,
            },
            Gene {
                first: 1,
                second: 0,
            },
        ],
        identified: 7,
    };
    let mut father = mother.clone();
    father.genes[0] = Gene::pure(1);
    father.genes[2] = Gene::pure(1);
    (s, t, mother, father)
}
