use mw_ruins::*;
use mw_worldgen::terrain::HeightSource;

struct FixedRolls(u16);
impl Rolls for FixedRolls {
    fn roll(&self, _: u32, _: i64, _: i64, _: i64) -> u16 {
        self.0
    }
}
struct Flat(i64);
impl HeightSource for Flat {
    fn surface(&self, _: i64, _: i64, _: i64) -> i64 {
        self.0
    }
}
fn sample() -> RuinPlan {
    let a = anchor_in_cell(&RuinConfig::default(), &FixedRolls(7), &Flat(70), 0, 0, 0).unwrap();
    plan_ruin(a, &FixedRolls(7), 0, 0)
}
mod world {
    mod loot;
    mod ruins;
    mod sites;
    mod stages;
}
