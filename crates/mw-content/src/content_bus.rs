//! Busbar lines, relay towers, terminals and remote stations from the data file.

use crate::content::{Content, ContentError};
use crate::data::BusDef;
use mw_machine::BusBlock;
use mw_world::BlockId;

impl Content {
    pub(crate) fn add_bus(
        &mut self,
        defs: &[BusDef],
        block: &dyn Fn(&str) -> Result<BlockId, ContentError>,
    ) -> Result<(), ContentError> {
        for d in defs {
            let kind = match d.kind.as_str() {
                "line" | "relay" if d.capacity == 0 => {
                    return Err(ContentError(format!("{}: bus capacity is zero", d.block)))
                }
                "line" | "relay" => BusBlock::Line {
                    capacity: d.capacity,
                    relay: d.kind == "relay",
                },
                "terminal" if (1..=mw_power::MAX_TIER).contains(&d.tier) => {
                    BusBlock::Terminal { tier: d.tier }
                }
                "remote" => BusBlock::Remote,
                other => {
                    return Err(ContentError(format!(
                        "{}: unknown bus kind {other}",
                        d.block
                    )))
                }
            };
            self.bus.push((block(&d.block)?, kind));
        }
        Ok(())
    }
}
