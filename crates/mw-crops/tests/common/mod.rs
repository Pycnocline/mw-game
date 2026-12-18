use mw_crops::{CropTable, Traits};
use mw_genome::Climate;
pub fn table() -> CropTable {
    CropTable::from_json(include_str!("../fixtures/crops.json")).unwrap()
}
pub const TEMPERATE: Climate = Climate { temp: 2, humid: 1 };
pub const SEED: Traits = Traits {
    growth: 8,
    fruit: 10,
    resist: 4,
};
