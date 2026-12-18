use mw_genome::{AlleleDef, Climate, LocusDef, MutationTable, Schema, Window};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CropDef {
    pub id: String,
    #[serde(flatten)]
    pub window: Window,
    pub stages: u8,
    pub stage_ms: u32,
    pub rate_milli: u32,
    pub produce: String,
    pub substrate: Option<String>,
    pub cap_items: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropTable {
    pub defs: Vec<CropDef>,
    pub schema: Schema,
    pub mutations: MutationTable,
}

#[derive(Deserialize)]
struct Input {
    crops: Vec<CropDef>,
    #[serde(default)]
    mutations: Vec<serde_json::Value>,
}

impl CropTable {
    pub fn from_json(s: &str) -> Result<Self, String> {
        let data: Input = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if !(1..=256).contains(&data.crops.len()) {
            return Err("a crop locus needs 1..=256 cultivars".into());
        }
        let mut ids = BTreeSet::new();
        let mut alleles = Vec::new();
        for crop in &data.crops {
            let w = crop.window;
            if !ids.insert(&crop.id)
                || crop.id.is_empty()
                || crop.produce.is_empty()
                || w.temp > 4
                || w.humid > 2
                || w.temp_tol > 4
                || w.humid_tol > 2
                || crop.stages == 0
                || crop.stage_ms == 0
                || crop.rate_milli > u32::MAX / 64
                || crop.substrate.as_deref() == Some("")
                || crop.cap_items.is_some_and(|v| v > u32::MAX / 64)
            {
                return Err(format!("invalid or duplicate crop '{}'", crop.id));
            }
            alleles.push(AlleleDef {
                id: crop.id.clone(),
                dominant: true,
            });
        }
        let schema = Schema {
            kind: "crop".into(),
            loci: vec![LocusDef {
                id: "species".into(),
                ordered: false,
                alleles,
            }],
        };
        let json = serde_json::json!({"locus":"species","rules":data.mutations});
        let mutations = MutationTable::from_json(&schema, &json.to_string())?;
        Ok(Self {
            defs: data.crops,
            schema,
            mutations,
        })
    }

    pub fn index(&self, id: &str) -> Option<u16> {
        self.schema.allele(0, id)
    }
    pub fn for_climate(&self, c: Climate) -> Vec<u16> {
        self.defs
            .iter()
            .enumerate()
            .filter(|(_, d)| d.window.check(c).is_ok())
            .map(|(i, _)| i as u16)
            .collect()
    }
    pub fn band_coverage(&self, min: u32) -> Result<(), Vec<(u8, u32)>> {
        let mut gaps = Vec::new();
        for temp in 0..=4 {
            let count = self
                .defs
                .iter()
                .filter(|d| d.window.temp.abs_diff(temp) <= d.window.temp_tol)
                .count() as u32;
            if count < min {
                gaps.push((temp, count));
            }
        }
        if gaps.is_empty() {
            Ok(())
        } else {
            Err(gaps)
        }
    }
}
