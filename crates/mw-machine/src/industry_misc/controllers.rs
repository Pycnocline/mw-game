//! Controller families of this group: tier ranges, block ids and, for the two
//! swap-mode families, the processes a controller can be set to.

/// The controllers of this group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Controller {
    /// Assembly line, t3 to t7.
    AssemblyLine,
    /// Culture tank, t2 to t4.
    Culture,
    /// Beam cavity, t4 to t7.
    Beam,
    /// Forming family, t2 to t6.
    Forming,
    /// Ore-complex family, t2 to t6.
    OreComplex,
    /// Server room, t2 to t5.
    ServerRoom,
    /// Compartment tank, t1 to t4.
    CompartmentTank,
}

impl Controller {
    /// Lowest and highest tier.
    pub fn tiers(self) -> (u8, u8) {
        match self {
            Self::AssemblyLine => (3, 7),
            Self::Culture => (2, 4),
            Self::Beam => (4, 7),
            Self::Forming | Self::OreComplex => (2, 6),
            Self::ServerRoom => (2, 5),
            Self::CompartmentTank => (1, 4),
        }
    }

    /// Block id at `tier`, or `None` outside the tier range.
    pub fn block_id(self, tier: u8) -> Option<String> {
        let (lo, hi) = self.tiers();
        let name = match self {
            Self::AssemblyLine => "assembly_line",
            Self::Culture => "culture",
            Self::Beam => "beam",
            Self::Forming => "forming",
            Self::OreComplex => "ore_complex",
            Self::ServerRoom => "server_room",
            Self::CompartmentTank => "compartment_tank",
        };
        (lo..=hi)
            .contains(&tier)
            .then(|| format!("base:{name}_controller_t{tier}"))
    }

    /// Processes a swap-mode controller covers; empty for the other families.
    pub fn modes(self) -> &'static [&'static str] {
        match self {
            Self::Forming => &["press_plate", "turn", "draw_wire", "form"],
            Self::OreComplex => &["crush", "wash", "separate_tailings"],
            _ => &[],
        }
    }
}

/// A swap-mode controller (forming or ore complex) set to one process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeController {
    family: Controller,
    tier: u8,
    mode: usize,
}

impl ModeController {
    /// A controller on its first process; `None` for a family without modes or a bad tier.
    pub fn new(family: Controller, tier: u8) -> Option<Self> {
        let ok = !family.modes().is_empty() && family.block_id(tier).is_some();
        ok.then_some(Self {
            family,
            tier,
            mode: 0,
        })
    }

    /// Block id of this controller.
    pub fn block_id(&self) -> String {
        self.family.block_id(self.tier).expect("tier checked")
    }

    /// The process now set.
    pub fn mode(&self) -> &'static str {
        self.family.modes()[self.mode]
    }

    /// Swaps to `name`; `false` (and no change) if the family lacks it.
    pub fn set_mode(&mut self, name: &str) -> bool {
        match self.family.modes().iter().position(|m| *m == name) {
            Some(i) => {
                self.mode = i;
                true
            }
            None => false,
        }
    }
}
