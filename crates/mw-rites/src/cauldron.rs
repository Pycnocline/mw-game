use crate::RiteError;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mod {
    Base,
    Delay,
    Boost,
    Spread,
}
pub fn mod_cost(m: Mod) -> u32 {
    if m == Mod::Delay {
        1
    } else {
        2
    }
}
pub fn add_mod(used: u32, m: Mod) -> Result<u32, RiteError> {
    used.checked_add(mod_cost(m))
        .filter(|&n| n <= 6)
        .ok_or(RiteError::NoCapacity)
}
