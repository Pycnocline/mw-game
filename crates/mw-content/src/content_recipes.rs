//! Station recipes as machine recipes.

use crate::content::{err, ContentError};
use mw_items::{Kind, RecipeRegistry};
use mw_machine::{Mode, Recipe};

const MILLI: u64 = 1000;

/// `Process` recipes of one station as machine recipes. Their `energy` is the
/// whole batch, so power is energy over time and must come out whole.
pub(crate) fn machine_recipes(
    reg: &RecipeRegistry,
    station: &str,
    tier: u8,
) -> Result<Vec<Recipe>, ContentError> {
    let mut out = Vec::new();
    for (index, r) in reg
        .all()
        .iter()
        .enumerate()
        .filter(|(_, r)| r.station == station)
    {
        let Kind::Process {
            inputs,
            time_ms,
            energy,
        } = &r.kind
        else {
            continue;
        };
        if *time_ms == 0 || u64::from(*energy) * MILLI % u64::from(*time_ms) != 0 {
            return err(format!(
                "recipe {}: energy {energy} over {time_ms} ms is not whole power",
                r.id
            ));
        }
        out.push(Recipe {
            id: index as u32,
            min_tier: tier,
            inputs: inputs.iter().map(|s| (s.item.0, s.count)).collect(),
            outputs: vec![(r.output.item.0, r.output.count)],
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: u64::from(*time_ms),
                power: u64::from(*energy) * MILLI / u64::from(*time_ms),
            }],
        });
    }
    Ok(out)
}
