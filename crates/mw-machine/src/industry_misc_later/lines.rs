//! Structures of the later phase: the foundry controller, the component line
//! with its casings, and reinforced glass.

/// Pieces one component-line batch makes.
pub const PIECES_PER_BATCH: u64 = 4;
/// Highest energy-port tier each reinforced glass tier (1 to 4) supports.
pub const GLASS_REACH: [u8; 4] = [2, 4, 6, 7];

/// The five components the line makes.
pub const COMPONENTS: [&str; 5] = [
    "casing",
    "control_board",
    "drive_part",
    "actuator",
    "fluid_part",
];

/// Processes a foundry controller can be set to.
pub const FOUNDRY_MODES: [&str; 3] = ["melt", "alloy", "cast"];

/// A foundry controller (t3 to t6): one structure, three processes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoundryController {
    tier: u8,
    mode: usize,
}

impl FoundryController {
    /// A controller of `tier`, set to melting; `None` outside t3 to t6.
    pub fn new(tier: u8) -> Option<Self> {
        (3..=6).contains(&tier).then_some(Self { tier, mode: 0 })
    }

    /// Block id of this controller.
    pub fn block_id(&self) -> String {
        format!("base:foundry_controller_t{}", self.tier)
    }

    /// Current process.
    pub fn mode(&self) -> &'static str {
        FOUNDRY_MODES[self.mode]
    }

    /// Switches process by name; `false` and no change for an unknown name.
    pub fn set_mode(&mut self, name: &str) -> bool {
        match FOUNDRY_MODES.iter().position(|m| *m == name) {
            Some(i) => {
                self.mode = i;
                true
            }
            None => false,
        }
    }
}

/// Block id of the line casing at `tier` (1 to 7).
pub fn casing_id(tier: u8) -> Option<String> {
    (1..=7)
        .contains(&tier)
        .then(|| format!("base:line_casing_t{tier}"))
}

/// A component line: a controller (t3 to t7) in a casing of some tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentLine {
    controller: u8,
    casing: u8,
}

impl ComponentLine {
    /// A line with controller tier 3 to 7 and casing tier 1 to 7.
    pub fn new(controller: u8, casing: u8) -> Option<Self> {
        ((3..=7).contains(&controller) && (1..=7).contains(&casing))
            .then_some(Self { controller, casing })
    }

    /// Block id of the controller.
    pub fn controller_id(&self) -> String {
        format!("base:component_line_controller_t{}", self.controller)
    }

    /// Highest component tier the casing allows.
    pub fn max_component_tier(&self) -> u8 {
        self.casing
    }

    /// A casing below the component's tier does not start the line.
    pub fn can_make(&self, component_tier: u8) -> bool {
        component_tier >= 1 && self.casing >= component_tier
    }

    /// Material of one batch (4 pieces) when assembling by hand would take
    /// `manual_per_piece` per piece: 10% less than by hand, rounded up so the
    /// line never takes less than 90%.
    pub fn batch_cost(manual_per_piece: u64) -> u64 {
        (manual_per_piece * PIECES_PER_BATCH * 9).div_ceil(10)
    }
}

/// Block id of reinforced glass at `tier` (1 to 4).
pub fn glass_id(tier: u8) -> Option<String> {
    (1..=4)
        .contains(&tier)
        .then(|| format!("base:reinforced_glass_t{tier}"))
}

/// Whether reinforced glass of `glass_tier` can sit in a glass position of a
/// culture tank, clean workshop or beam cavity whose energy port is
/// `port_tier`: tier 1 reaches port t2, tier 2 t4, tier 3 t6, tier 4 t7.
pub fn glass_supports(glass_tier: u8, port_tier: u8) -> bool {
    (1..=4).contains(&glass_tier) && port_tier <= GLASS_REACH[glass_tier as usize - 1]
}
