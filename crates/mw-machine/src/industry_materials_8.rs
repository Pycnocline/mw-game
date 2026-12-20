//! Materials, machine components and hand tools of the industry core (group
//! `industry-materials-8`).
//!
//! Pure integer rules with no clock of their own: molten portions, the ten base
//! materials, what each component tier grants a machine, and the two hand tools'
//! batch counts. Where the design gives no number (powder returned as loss, port
//! throughput, base station count) nothing is modelled here; see the shard README.

/// Millilitres in one molten portion, the middle state of smelting and casting.
pub const MOLTEN_PORTION_ML: u32 = 120;
/// Highest component tier (`t1`..`t7`).
pub const MAX_COMPONENT_TIER: u8 = 7;
/// Most extra work stations a control board can add above the base count.
pub const MAX_EXTRA_STATIONS: u8 = 2;
/// Ingots one hammer batch takes.
pub const HAMMER_INGOTS_PER_BATCH: u32 = 3;
/// Plates one hammer batch gives.
pub const HAMMER_PLATES_PER_BATCH: u32 = 2;
/// Ingots the file turns into one rod.
pub const FILE_INGOTS_PER_ROD: u32 = 1;

/// Static facts of one base material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialSpec {
    /// Short key; the shard id is `material:<key>`.
    pub key: &'static str,
    /// Processing tier (加工档).
    pub process_tier: u8,
    /// Hardness on the design's scale.
    pub hardness: u8,
    /// Whether the material conducts electricity.
    pub conductive: bool,
    /// True for alloys, false for pure metals.
    pub alloy: bool,
}

const fn m(
    key: &'static str,
    process_tier: u8,
    hardness: u8,
    conductive: bool,
    alloy: bool,
) -> MaterialSpec {
    MaterialSpec {
        key,
        process_tier,
        hardness,
        conductive,
        alloy,
    }
}

/// The ten metals and alloys of this group, in design order.
pub const MATERIALS: [MaterialSpec; 10] = [
    m("copper", 0, 2, true, false),
    m("tin", 0, 1, true, false),
    m("lead", 0, 1, false, false),
    m("zinc", 1, 3, false, false),
    m("bronze", 1, 4, false, true),
    m("iron", 1, 5, false, false),
    m("gold", 1, 2, true, false),
    m("silver", 1, 2, true, false),
    m("nickel", 2, 4, false, false),
    m("steel", 2, 6, false, true),
];

/// Looks a material up by its short key.
pub fn material(key: &str) -> Option<&'static MaterialSpec> {
    MATERIALS.iter().find(|s| s.key == key)
}

/// Millilitres held by `portions` molten portions.
pub fn portions_to_ml(portions: u32) -> u64 {
    u64::from(portions) * u64::from(MOLTEN_PORTION_ML)
}

/// Whole portions in `ml` millilitres, and the millilitres left over.
pub fn ml_to_portions(ml: u64) -> (u64, u32) {
    let unit = u64::from(MOLTEN_PORTION_ML);
    (ml / unit, (ml % unit) as u32)
}

/// Equipment level a casing of `casing_tier` gives, which is also the highest
/// supply tier the machine accepts. Tiers above `t7` count as `t7`.
pub fn casing_supply_cap(casing_tier: u8) -> u8 {
    casing_tier.min(MAX_COMPONENT_TIER)
}

/// Extra parallel stations from a control board: one per tier above the device
/// level, at most [`MAX_EXTRA_STATIONS`].
pub fn extra_stations(board_tier: u8, device_level: u8) -> u8 {
    board_tier
        .saturating_sub(device_level)
        .min(MAX_EXTRA_STATIONS)
}

/// Whether a drive of `drive_tier` unlocks the overclock mode: it must be at
/// least one tier above the device.
pub fn overclock_unlocked(drive_tier: u8, device_level: u8) -> bool {
    drive_tier > device_level
}

/// Tier of pressing and forming processes an actuator of `actuator_tier` can run.
pub fn forming_tier(actuator_tier: u8) -> u8 {
    actuator_tier.min(MAX_COMPONENT_TIER)
}

/// Result of working a stack of ingots by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandCraft {
    /// Whole batches (or rods) made.
    pub batches: u32,
    /// Finished pieces made.
    pub made: u32,
    /// Ingots not used.
    pub ingots_left: u32,
}

/// Hammering `ingots`: every 3 ingots make 2 plates. The wear returned as powder
/// is not specified by the design and is not counted here.
pub fn hammer_plates(ingots: u32) -> HandCraft {
    let batches = ingots / HAMMER_INGOTS_PER_BATCH;
    HandCraft {
        batches,
        made: batches * HAMMER_PLATES_PER_BATCH,
        ingots_left: ingots % HAMMER_INGOTS_PER_BATCH,
    }
}

/// Filing `ingots` into rods: 1 ingot makes 1 rod.
pub fn file_rods(ingots: u32) -> HandCraft {
    let rods = ingots / FILE_INGOTS_PER_ROD;
    HandCraft {
        batches: rods,
        made: rods,
        ingots_left: ingots - rods * FILE_INGOTS_PER_ROD,
    }
}
