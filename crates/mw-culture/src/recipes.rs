use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Recipe {
    pub inputs: Vec<(String, u32)>,
    pub outputs: Vec<(String, u32)>,
    pub partial: Option<String>,
    pub duration_ms: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct StrainDef {
    pub id: String,
    pub optimal_temp: u8,
    pub recipe: Recipe,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct VatRules {
    pub strains: Vec<StrainDef>,
    pub group_colony: u32,
    pub colony_cap: u32,
    pub base_power_w: u32,
    pub shift_power_w: u32,
    pub hand_time_x: u64,
}

pub(crate) fn valid_amounts(items: &[(String, u32)], times: u32) -> bool {
    let mut names = BTreeSet::new();
    items.iter().all(|(id, n)| {
        !id.is_empty() && names.insert(id) && *n > 0 && n.checked_mul(times).is_some()
    })
}
impl VatRules {
    pub fn from_json(s: &str) -> Result<Self, String> {
        let r: Self = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if r.group_colony == 0
            || r.group_colony > r.colony_cap
            || r.hand_time_x == 0
            || r.strains.is_empty()
            || u64::from(r.base_power_w) + u64::from(r.shift_power_w) * 4 > u64::from(u32::MAX)
        {
            return Err("invalid vat parameters".into());
        }
        let max = r.colony_cap / r.group_colony;
        let mut ids = BTreeSet::new();
        for d in &r.strains {
            let p = &d.recipe;
            if d.id.is_empty()
                || !ids.insert(&d.id)
                || d.optimal_temp > 4
                || p.duration_ms == 0
                || p.duration_ms.checked_mul(r.hand_time_x).is_none()
                || p.inputs.is_empty()
                || p.outputs.is_empty()
                || !valid_amounts(&p.inputs, max)
                || !valid_amounts(&p.outputs, max)
                || p.partial
                    .as_ref()
                    .is_some_and(|id| !p.inputs.iter().any(|(key, _)| key == id))
            {
                return Err(format!("invalid strain '{}'", d.id));
            }
        }
        Ok(r)
    }
}
