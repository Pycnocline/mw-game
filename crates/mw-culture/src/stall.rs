use mw_genome::EnvMiss;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StallReason {
    NoIndividual,
    Power { have: u32, need: u32 },
    Overvolt,
    Env(Vec<EnvMiss>),
    Supply { item: String, missing: u32 },
    Space { item: String, missing: u32 },
    Capped { item: String, discarded: u64 },
}
impl StallReason {
    pub fn rank(&self) -> u8 {
        match self {
            Self::NoIndividual => 1,
            Self::Power { .. } | Self::Overvolt => 2,
            Self::Env(_) => 3,
            Self::Supply { .. } => 4,
            Self::Space { .. } => 5,
            Self::Capped { .. } => 6,
        }
    }
    pub fn blocks(&self) -> bool {
        self.rank() < 6
    }
}

/// The integration layer maps an absent queen or archive to NoIndividual,
/// a climate miss to Env, dry soil and missing substrate or food to Supply,
/// then uses the same Power and Space cases for all production devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StallReport(Vec<StallReason>);
impl StallReport {
    pub fn new(mut v: Vec<StallReason>) -> Self {
        v.sort_by_key(StallReason::rank);
        Self(v)
    }
    pub fn primary(&self) -> Option<&StallReason> {
        self.0.first()
    }
    pub fn all(&self) -> &[StallReason] {
        &self.0
    }
    pub fn eta_empty(&self) -> bool {
        self.0.iter().any(StallReason::blocks)
    }
}
