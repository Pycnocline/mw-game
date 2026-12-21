//! Signal parts: the manual or timed switch, the stock sensor and the
//! structure's signal port.

/// A switch on a signal line, set by hand or cycling on a timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalSwitch {
    /// Held on or off by the player.
    Manual(bool),
    /// On for `on_ms`, then off for `off_ms`, from game time 0.
    Timed {
        /// Game milliseconds of each on phase.
        on_ms: u64,
        /// Game milliseconds of each off phase.
        off_ms: u64,
    },
}

impl SignalSwitch {
    /// A timed switch; both phases must be longer than 0.
    pub fn timed(on_ms: u64, off_ms: u64) -> Option<Self> {
        (on_ms > 0 && off_ms > 0).then_some(Self::Timed { on_ms, off_ms })
    }

    /// What the switch sends at game time `now_ms`.
    pub fn output(&self, now_ms: u64) -> bool {
        match *self {
            Self::Manual(on) => on,
            Self::Timed { on_ms, off_ms } => now_ms % (on_ms + off_ms) < on_ms,
        }
    }
}

/// Which side of the set value the sensor fires on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compare {
    /// Fires when the stock is above the set value.
    Above,
    /// Fires when the stock is below the set value.
    Below,
}

/// Reads a chest, warehouse or tank and sends a signal against a set value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StockSensor {
    /// The set value.
    pub setpoint: u64,
    /// Which side fires.
    pub compare: Compare,
}

impl StockSensor {
    /// Whether the signal is on for `stock`; equal to the set value is neither
    /// above nor below.
    pub fn signal(&self, stock: u64) -> bool {
        match self.compare {
            Compare::Above => stock > self.setpoint,
            Compare::Below => stock < self.setpoint,
        }
    }
}

/// What a structure is doing, as its signal port reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructState {
    /// Working.
    Running,
    /// Waiting for material.
    MissingMaterial,
    /// Output storage is full.
    Full,
    /// Stopped.
    Stopped,
}

impl StructState {
    /// The four states, each with a line of its own.
    pub const ALL: [StructState; 4] = [
        Self::Running,
        Self::MissingMaterial,
        Self::Full,
        Self::Stopped,
    ];
}

/// The structure's signal port: sends the state out and takes a switch in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortSignal {
    received: Option<bool>,
}

impl PortSignal {
    /// Takes the level of the incoming switch signal.
    pub fn receive(&mut self, on: bool) {
        self.received = Some(on);
    }

    /// The state the structure acts on: an incoming off signal stops it, whatever
    /// it would be doing; with no signal received, or on, it keeps its own state.
    pub fn effective(&self, own: StructState) -> StructState {
        if self.received == Some(false) {
            StructState::Stopped
        } else {
            own
        }
    }

    /// Whether the line for `line` is lit when the structure is in `own`: one
    /// line per state, exactly one lit.
    pub fn lit(&self, own: StructState, line: StructState) -> bool {
        self.effective(own) == line
    }
}
