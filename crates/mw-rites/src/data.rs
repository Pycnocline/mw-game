use serde::{de::DeserializeOwned, Deserialize, Serialize};

/// A versioned snapshot of one rule object. No clocks or global state are read on restore.
pub trait RiteState: Serialize + DeserializeOwned + Sized {
    fn valid(&self) -> bool;
    fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&(1u8, self)).expect("finite integer state")
    }
    fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let (version, state): (u8, Self) =
            serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if version != 1 || !state.valid() {
            return Err("无效的仪式存档".into());
        }
        Ok(state)
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantWeights {
    pub grass: u32,
    pub leaves: u32,
    pub flowers: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Runes {
    pub capacity_ml: u32,
    pub speed_per_s: u32,
}
impl Runes {
    pub(crate) fn valid(&self) -> bool {
        (1..=(u32::MAX - 10000) / 12).contains(&self.capacity_ml)
            && (1..=(u32::MAX - 20) / 12).contains(&self.speed_per_s)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ModuleRules {
    pub regular_max: u8,
    pub over_cost: [u32; 2],
    pub load_max: u8,
}
impl ModuleRules {
    pub(crate) fn valid(&self) -> bool {
        self.regular_max == 3 && self.load_max == 3 && !self.over_cost.contains(&0)
    }
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copyable {
    pub leather: bool,
    pub iron_ingot: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiteData {
    pub plants: PlantWeights,
    pub runes: Runes,
    pub modules: ModuleRules,
    pub copyable: Copyable,
}
impl RiteData {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let d: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if !d.modules.valid() || !d.runes.valid() {
            return Err("无效的符文或超限配置".into());
        }
        Ok(d)
    }
    pub fn builtin() -> &'static Self {
        static DATA: std::sync::OnceLock<RiteData> = std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            Self::parse(include_bytes!("../data/rites.json")).expect("checked rites data")
        })
    }
}
