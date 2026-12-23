use mw_coord::Coord;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turret {
    pub(crate) tier: u8,
    pub(crate) energy: u32,
    pub(crate) capacity: u32,
    pub(crate) cooldown_ms: u64,
    pub(crate) status: TurretStatus,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub id: u64,
    pub pos: [Coord; 3],
    /// True only for hostile creatures. Hosts always classify players as false.
    pub hostile: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub target: u64,
    pub damage: u32,
    pub energy: u32,
    pub at_ms: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurretStatus {
    Idle,
    Firing,
    NoPower,
}
impl TurretStatus {
    pub fn warning(self) -> Option<&'static str> {
        (self == Self::NoPower).then_some("守卫塔缺电")
    }
}
impl Turret {
    pub fn new(tier: u8, capacity: u32) -> Self {
        assert!(matches!(tier, 1 | 2), "invalid turret tier");
        Self {
            tier,
            capacity,
            energy: 0,
            cooldown_ms: 0,
            status: TurretStatus::Idle,
        }
    }
    pub fn charge(&mut self, units: u32) -> u32 {
        let added = units.min(self.capacity - self.energy);
        self.energy += added;
        if self.status == TurretStatus::NoPower && self.energy >= self.stats().2 {
            self.status = TurretStatus::Idle;
        }
        added
    }
    pub fn energy(&self) -> u32 {
        self.energy
    }
    pub fn status(&self) -> TurretStatus {
        self.status
    }
    fn stats(&self) -> (u32, u32, u32) {
        if self.tier == 1 {
            (16, 6, 200)
        } else {
            (24, 10, 400)
        }
    }

    /// Shot times are offsets in the half-open interval [0, dt_ms).
    /// The caller supplies a snapshot of live targets at every input change.
    pub fn tick(&mut self, dt_ms: u64, pos: [Coord; 3], targets: &[Target]) -> Vec<Shot> {
        let mut shots = Vec::new();
        if dt_ms == 0 {
            return shots;
        }
        let (radius, damage, energy) = self.stats();
        let nearest = targets
            .iter()
            .filter(|t| t.hostile)
            .filter_map(|t| Some((crate::within(t.pos, pos, radius)?, t.id)))
            .min();
        let Some((_, target)) = nearest else {
            self.status = TurretStatus::Idle;
            self.cooldown_ms = self.cooldown_ms.saturating_sub(dt_ms);
            return shots;
        };
        let mut at_ms = self.cooldown_ms;
        while at_ms < dt_ms && self.energy >= energy {
            shots.push(Shot {
                target,
                damage,
                energy,
                at_ms,
            });
            self.energy -= energy;
            at_ms += 1000;
        }
        self.cooldown_ms = at_ms.saturating_sub(dt_ms);
        self.status = if self.energy < energy {
            TurretStatus::NoPower
        } else {
            TurretStatus::Firing
        };
        shots
    }
}
