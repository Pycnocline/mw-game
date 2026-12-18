#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Burn {
    Solid,
    Liquid,
    Gas,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fuel {
    pub id: &'static str,
    pub burn: Burn,
    pub heat: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertError {
    WrongClass,
    NotFuel,
}

use Burn::*;
pub const FUELS: &[Fuel] = &[
    Fuel {
        id: "firewood",
        burn: Solid,
        heat: 300,
    },
    Fuel {
        id: "charcoal",
        burn: Solid,
        heat: 800,
    },
    Fuel {
        id: "coal",
        burn: Solid,
        heat: 1_000,
    },
    Fuel {
        id: "coke",
        burn: Solid,
        heat: 1_600,
    },
    Fuel {
        id: "plant_oil",
        burn: Liquid,
        heat: 200,
    },
    Fuel {
        id: "light_oil",
        burn: Liquid,
        heat: 600,
    },
    Fuel {
        id: "refined_fuel",
        burn: Liquid,
        heat: 1_800,
    },
    Fuel {
        id: "fuel_gas",
        burn: Gas,
        heat: 300,
    },
    Fuel {
        id: "high_energy_fuel",
        burn: Liquid,
        heat: 4_000,
    },
    // Provisional until the content table fixes peat's value.
    Fuel {
        id: "peat",
        burn: Solid,
        heat: 500,
    },
];

pub fn heat_of(id: &str) -> Option<&'static Fuel> {
    FUELS
        .iter()
        .find(|f| f.id == id.strip_prefix("base:").unwrap_or(id))
}
pub fn milli_heat(f: &Fuel, n: u64) -> u64 {
    let scale = if f.burn == Solid { 1000 } else { 10 };
    f.heat.saturating_mul(scale).saturating_mul(n)
}
