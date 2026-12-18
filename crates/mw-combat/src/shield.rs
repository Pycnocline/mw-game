pub const SHIELD_MAX: u32 = 100;
pub const BLOCK_COST: u32 = 5;
pub const REGEN_DELAY_MS: u64 = 1_000;
pub const REGEN_PER_S: u32 = 25;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shield {
    pub(crate) max: u32,
    pub(crate) value: u32,
    pub(crate) raised: bool,
    pub(crate) lowered_at_ms: u64,
    pub(crate) needs_release: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockOutcome {
    pub blocked: u32,
    pub passed: u32,
    pub auto_lowered: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaiseError {
    NeedsRelease,
    Empty,
}

fn in_front(facing: (i32, i32), from: (i32, i32)) -> bool {
    let (x, z) = (i64::from(facing.0), i64::from(facing.1));
    let (a, b) = (i64::from(from.0), i64::from(from.1));
    // Two MIN*MIN products can sum to 2^63. Saturation still includes
    // every representable cross product on this positive boundary.
    let dot = (x * a).saturating_add(z * b);
    let cross = x * b - z * a;
    dot > 0 && cross.unsigned_abs() <= dot as u64
}

impl Shield {
    pub fn new(max: u32) -> Self {
        Self {
            max,
            value: max,
            raised: false,
            lowered_at_ms: 0,
            needs_release: false,
        }
    }
    pub fn raise(&mut self, now_ms: u64) -> Result<(), RaiseError> {
        if self.needs_release {
            return Err(RaiseError::NeedsRelease);
        }
        let value = self.value_at(now_ms);
        if value < BLOCK_COST {
            return Err(RaiseError::Empty);
        }
        self.value = value;
        self.raised = true;
        Ok(())
    }
    pub fn lower(&mut self, now_ms: u64) {
        if self.raised {
            self.lowered_at_ms = now_ms;
        }
        self.raised = false;
        self.needs_release = false;
    }
    pub fn value_at(&self, now_ms: u64) -> u32 {
        if self.raised {
            return self.value;
        }
        let ticks = now_ms
            .saturating_sub(self.lowered_at_ms)
            .saturating_sub(REGEN_DELAY_MS)
            / 1000;
        (u64::from(self.value) + ticks * u64::from(REGEN_PER_S)).min(u64::from(self.max)) as u32
    }
    pub fn move_speed_percent(&self) -> u32 {
        if self.raised {
            50
        } else {
            100
        }
    }
    pub fn block(
        &mut self,
        dmg: u32,
        facing: (i32, i32),
        from: (i32, i32),
        now_ms: u64,
    ) -> BlockOutcome {
        let blocked = if self.raised && in_front(facing, from) {
            dmg.min(self.value / BLOCK_COST)
        } else {
            0
        };
        self.value -= blocked * BLOCK_COST;
        let auto_lowered = self.raised && self.value < BLOCK_COST;
        if auto_lowered {
            self.lower(now_ms);
            self.needs_release = true;
        }
        BlockOutcome {
            blocked,
            passed: dmg - blocked,
            auto_lowered,
        }
    }
}
