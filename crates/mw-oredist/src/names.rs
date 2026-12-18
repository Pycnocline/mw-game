//! 跨存档与内容清单的流体名只在这里归一。
pub const CRUDE: &str = "crude_oil";
pub const GAS: &str = "light_gas";
pub const WATER: &str = "water";
pub const BRINE: &str = "fluid_brine";
pub const GEOTHERMAL: &str = "fluid_geothermal";
pub const NEAR: &str = "fluid_noble_near";
pub const FAR: &str = "fluid_noble_far";
pub const DEEP: &str = "fluid_noble_deep";

pub fn canonical(id: &str) -> &str {
    match id.strip_prefix("base:").unwrap_or(id) {
        "fluid_crude" => CRUDE,
        "fluid_gas" => GAS,
        "fluid_water" => WATER,
        other => other,
    }
}

pub(crate) fn rate(id: &str) -> Option<(u32, u32)> {
    Some(match id {
        CRUDE | GEOTHERMAL => (400, 1200),
        GAS => (600, 1600),
        WATER => (800, 2000),
        BRINE => (500, 1400),
        NEAR | FAR | DEEP => (200, 800),
        _ => return None,
    })
}
