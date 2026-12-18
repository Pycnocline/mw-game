use crate::essence::Spectrum;

/// Time the cauldron needs for one item.
pub const CAULDRON_MS: u64 = 60_000;
const MAX_KINDS: usize = 4;
const MAX_EACH: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CauldronError {
    /// The yield has more than 4 kinds of essence.
    TooManyKinds,
    /// One essence would pass 20 after adding.
    Full,
}

/// Cauldron (first piece): no power, half of every amount rounded down, the rest
/// is lost. `held` is what the cauldron already holds. Returns the new contents,
/// or an error and no change when it would not fit; nothing partial is taken.
pub fn cauldron(held: &Spectrum, item: &Spectrum) -> Result<Spectrum, CauldronError> {
    let mut out = *held;
    let mut half = *item;
    half.div(2);
    out.add(&half, 1);
    if out.kinds() > MAX_KINDS {
        return Err(CauldronError::TooManyKinds);
    }
    if out.0.iter().any(|&n| n > MAX_EACH) {
        return Err(CauldronError::Full);
    }
    Ok(out)
}
