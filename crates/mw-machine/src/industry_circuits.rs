//! Clean-room rules of the industry core (group `industry-circuits`): filter
//! caps, the cleanliness a door breaks, and the chip yield locked when a batch
//! starts.
//!
//! Integer only and clock-free. How fast cleanliness rises, wafer counts and
//! recipes are not in the design yet; callers pass the points to add and the
//! shard README lists the gaps.

/// Cleanliness the door drops the room to, at most.
pub const DOOR_OPEN_PURITY: u8 = 70;
/// Chips a full batch makes.
pub const BATCH_CHIPS: u8 = 8;

/// Filter tier (1 to 3): sets the cleanliness ceiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Filter {
    /// Ceiling 95.
    T1,
    /// Ceiling 99.
    T2,
    /// Ceiling 100.
    T3,
}

impl Filter {
    /// The filter of `tier`, or `None` outside 1 to 3.
    pub fn from_tier(tier: u8) -> Option<Self> {
        match tier {
            1 => Some(Self::T1),
            2 => Some(Self::T2),
            3 => Some(Self::T3),
            _ => None,
        }
    }

    /// Highest cleanliness the room can reach with this filter.
    pub fn cap(self) -> u8 {
        match self {
            Self::T1 => 95,
            Self::T2 => 99,
            Self::T3 => 100,
        }
    }

    /// Item id.
    pub fn id(self) -> String {
        format!("base:filter_t{}", self as u8 + 1)
    }
}

/// Chips a batch makes when it starts at `purity`: 8 from 99, 7 from 95,
/// 6 from 90. Below 90 the design gives no figure, so the batch cannot start.
pub fn chips_at(purity: u8) -> Option<u8> {
    match purity {
        99.. => Some(BATCH_CHIPS),
        95..=98 => Some(7),
        90..=94 => Some(6),
        _ => None,
    }
}

/// A started batch: the yield is fixed at the start and nothing later changes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Batch {
    /// Chips this batch will deliver.
    pub chips: u8,
}

impl Batch {
    /// Silicon fines returned for the chips not made; chips and fines always
    /// add up to a full batch.
    pub fn fines(&self) -> u8 {
        BATCH_CHIPS - self.chips
    }
}

/// A clean room of one controller tier (3 to 6) with its filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CleanRoom {
    tier: u8,
    filter: Filter,
    purity: u8,
}

impl CleanRoom {
    /// A new room at cleanliness 0, or `None` outside controller tiers 3 to 6.
    pub fn new(tier: u8, filter: Filter) -> Option<Self> {
        (3..=6).contains(&tier).then_some(Self {
            tier,
            filter,
            purity: 0,
        })
    }

    /// Block id of the controller.
    pub fn block_id(&self) -> String {
        format!("base:cleanroom_controller_t{}", self.tier)
    }

    /// Current cleanliness, 0 to 100.
    pub fn purity(&self) -> u8 {
        self.purity
    }

    /// Ceiling of this room's filter.
    pub fn cap(&self) -> u8 {
        self.filter.cap()
    }

    /// Swaps the filter; cleanliness above the new ceiling falls to it.
    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
        self.purity = self.purity.min(filter.cap());
    }

    /// Raises cleanliness by `points`, never past the filter's ceiling.
    pub fn raise(&mut self, points: u8) {
        self.purity = self.purity.saturating_add(points).min(self.cap());
    }

    /// Lowers cleanliness by `points`, never below 0.
    pub fn lower(&mut self, points: u8) {
        self.purity = self.purity.saturating_sub(points);
    }

    /// Opens the door: cleanliness falls to 70 if it was higher, else stays.
    pub fn open_door(&mut self) {
        self.purity = self.purity.min(DOOR_OPEN_PURITY);
    }

    /// Starts a batch at the current cleanliness, or `None` if it is too low.
    pub fn start_batch(&self) -> Option<Batch> {
        chips_at(self.purity).map(|chips| Batch { chips })
    }
}

/// Wafer item id of process generation `g` (2 to 5).
pub fn wafer_id(g: u8) -> Option<String> {
    (2..=5).contains(&g).then(|| format!("base:wafer_g{g}"))
}

/// Chip item id of process generation `g` (2 to 5).
pub fn chip_id(g: u8) -> Option<String> {
    (2..=5).contains(&g).then(|| format!("base:chip_g{g}"))
}
