//! Who may open what: container lock, face valve, program disk, pouch.

/// Who asks to use a locked container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    /// A player, by id.
    Player(u32),
    /// A pipe or cover, by device id.
    Device(u32),
}

/// The lock cylinder's record: one owner and a list of authorised ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    owner: u32,
    players: Vec<u32>,
    devices: Vec<u32>,
}

impl Lock {
    /// A lock owned by `owner`.
    pub fn new(owner: u32) -> Self {
        Self {
            owner,
            players: Vec::new(),
            devices: Vec::new(),
        }
    }

    /// Authorises `actor`; only the owner may. Returns whether it was done.
    pub fn grant(&mut self, by: u32, actor: Actor) -> bool {
        if by != self.owner {
            return false;
        }
        let list = match actor {
            Actor::Player(_) => &mut self.players,
            Actor::Device(_) => &mut self.devices,
        };
        let (Actor::Player(id) | Actor::Device(id)) = actor;
        if !list.contains(&id) {
            list.push(id);
        }
        true
    }

    /// Removes an authorisation; only the owner may.
    pub fn revoke(&mut self, by: u32, actor: Actor) -> bool {
        if by != self.owner {
            return false;
        }
        match actor {
            Actor::Player(id) => self.players.retain(|p| *p != id),
            Actor::Device(id) => self.devices.retain(|d| *d != id),
        }
        true
    }

    /// Authorised players, in grant order, for the owner's window.
    pub fn players(&self) -> &[u32] {
        &self.players
    }

    /// Whether `actor` may insert and take.
    pub fn allows(&self, actor: Actor) -> bool {
        match actor {
            Actor::Player(id) => id == self.owner || self.players.contains(&id),
            Actor::Device(id) => self.devices.contains(&id),
        }
    }
}

/// What the face valve lets through on one face of a machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceMode {
    /// Pipes may only put things in.
    InOnly,
    /// Pipes may only take things out.
    OutOnly,
    /// Nothing passes.
    Closed,
}

impl FaceMode {
    /// Whether a pipe may insert through this face.
    pub fn allows_insert(self) -> bool {
        self == FaceMode::InOnly
    }

    /// Whether a pipe may take out through this face.
    pub fn allows_extract(self) -> bool {
        self == FaceMode::OutOnly
    }
}

/// A program disk holds one program (opaque bytes).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Disk {
    program: Option<Vec<u8>>,
}

impl Disk {
    /// Writes a program, replacing the old one.
    pub fn write(&mut self, program: Vec<u8>) {
        self.program = Some(program);
    }

    /// The stored program.
    pub fn program(&self) -> Option<&[u8]> {
        self.program.as_deref()
    }

    /// Copies the program onto `other`, replacing its program. The source
    /// keeps its own. `false` when this disk is blank.
    pub fn copy_to(&self, other: &mut Disk) -> bool {
        match &self.program {
            Some(p) => {
                other.program = Some(p.clone());
                true
            }
            None => false,
        }
    }
}

/// Highest frequency code (three digits).
pub const FREQ_MAX: u16 = 999;

/// Why the pouch did not open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PouchError {
    /// No code set.
    NoCode,
    /// Not enough charge.
    NoCharge,
}

/// The carried frequency endpoint; opens the shared inventory of its code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pouch {
    code: Option<u16>,
    charge: u32,
}

impl Pouch {
    /// Sets the code (000 to 999). `false` above [`FREQ_MAX`].
    pub fn set_code(&mut self, code: u16) -> bool {
        (code <= FREQ_MAX).then(|| self.code = Some(code)).is_some()
    }

    /// Adds charge.
    pub fn charge(&mut self, units: u32) {
        self.charge = self.charge.saturating_add(units);
    }

    /// Charge left.
    pub fn charge_left(&self) -> u32 {
        self.charge
    }

    /// Opens the inventory of the code, spending `cost` charge. The stock
    /// rules are those of the shared chest and are not changed.
    pub fn open(&mut self, cost: u32) -> Result<u16, PouchError> {
        let code = self.code.ok_or(PouchError::NoCode)?;
        if self.charge < cost {
            return Err(PouchError::NoCharge);
        }
        self.charge -= cost;
        Ok(code)
    }
}
