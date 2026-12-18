use crate::{bounded, Mu};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HydrogenChain {
    pub electrolyzer_permille: u64,
    pub cell_permille: u64,
}
pub const CHAIN: HydrogenChain = HydrogenChain {
    electrolyzer_permille: 800,
    cell_permille: 500,
};
fn product(c: &HydrogenChain) -> u64 {
    c.electrolyzer_permille.min(1000) * c.cell_permille.min(1000)
}
pub fn round_trip_permille(c: &HydrogenChain) -> u64 {
    product(c) / 1000
}
pub fn hydrogen_energy_back(in_mu: Mu, c: &HydrogenChain) -> Mu {
    bounded(u128::from(in_mu) * u128::from(product(c)) / 1_000_000)
}
