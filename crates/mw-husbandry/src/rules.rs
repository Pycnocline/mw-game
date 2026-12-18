use mw_genome::{Fallbacks, Genome, MutationTable, Schema, Window};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Product {
    pub item: String,
    pub rate_milli: u32,
    pub cap_items: Option<u32>,
    pub metal: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeeSpecies {
    pub allele: String,
    pub center: Window,
    pub products: Vec<Product>,
    pub fallback: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeeRules {
    pub schema: Schema,
    pub mutations: MutationTable,
    pub species: Vec<BeeSpecies>,
    pub cycle_ms: u32,
    pub(crate) values: BTreeMap<String, Vec<u32>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeeStats {
    pub species: usize,
    pub work_percent: u32,
    pub life_cycles: u32,
    pub drones: u32,
    pub window: Window,
}

#[derive(Deserialize)]
struct Input {
    schema: serde_json::Value,
    mutations: serde_json::Value,
    values: BTreeMap<String, Vec<u32>>,
    species: Vec<InputSpecies>,
    cycle_ms: Option<u32>,
}

#[derive(Deserialize)]
struct InputSpecies {
    allele: String,
    temp: u8,
    humid: u8,
    products: Vec<Product>,
    fallback: Option<String>,
}

impl BeeRules {
    pub fn from_json(s: &str) -> Result<Self, String> {
        let data: Input = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let schema = Schema::from_json(&data.schema.to_string())?;
        let mutations = MutationTable::from_json(&schema, &data.mutations.to_string())?;
        let locus = schema.locus("species").ok_or("missing species")?;
        let cycle_ms = data.cycle_ms.unwrap_or(20_000);
        if schema.kind != "bee" || mutations.locus != locus || cycle_ms == 0 {
            return Err("invalid bee schema, mutation locus or cycle".into());
        }
        for (id, min, max) in [
            ("work", 1, u32::MAX - 120),
            ("life", 1, u32::MAX / 2),
            ("fecundity", 1, 3),
            ("temp_tol", 0, 2),
            ("humid_tol", 0, 2),
        ] {
            let i = schema
                .locus(id)
                .ok_or_else(|| format!("missing locus {id}"))?;
            if !data.values.get(id).is_some_and(|v| {
                v.len() == schema.loci[i].alleles.len() && v.iter().all(|n| (min..=max).contains(n))
            }) {
                return Err(format!("invalid values for {id}"));
            }
        }
        let mut by_id = BTreeMap::new();
        for row in data.species {
            let id = row.allele;
            if by_id.contains_key(&id)
                || schema.allele(locus, &id).is_none()
                || row.temp > 4
                || row.humid > 2
            {
                return Err(format!("invalid species {id}"));
            }
            let mut items = BTreeSet::new();
            let mut metals = 0;
            for p in &row.products {
                if p.item.is_empty()
                    || !items.insert(&p.item)
                    || p.rate_milli == 0
                    || p.cap_items == Some(0)
                {
                    return Err(format!("invalid product {id}/{}", p.item));
                }
                if p.metal.is_some() {
                    metals += 1;
                    if p.cap_items != Some(1) || metals > 1 {
                        return Err(format!("invalid metal cap for {id}"));
                    }
                }
            }
            let center = Window {
                temp: row.temp,
                humid: row.humid,
                temp_tol: 0,
                humid_tol: 0,
            };
            by_id.insert(
                id.clone(),
                BeeSpecies {
                    allele: id,
                    center,
                    products: row.products,
                    fallback: row.fallback,
                },
            );
        }
        for row in by_id.values() {
            if let Some(id) = &row.fallback {
                if by_id.get(id).is_none_or(|base| base.fallback.is_some()) {
                    return Err(format!("{} needs a base fallback, got {id}", row.allele));
                }
            }
        }
        let species = schema.loci[locus]
            .alleles
            .iter()
            .map(|a| {
                by_id
                    .remove(&a.id)
                    .ok_or_else(|| format!("missing species {}", a.id))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            schema,
            mutations,
            species,
            cycle_ms,
            values: data.values,
        })
    }

    pub fn stats(&self, g: &Genome) -> BeeStats {
        let expressed = |id| g.expressed(&self.schema, self.schema.locus(id).unwrap()) as usize;
        let value = |id| self.values[id][expressed(id)];
        let species = expressed("species");
        let window = Window {
            temp_tol: value("temp_tol") as u8,
            humid_tol: value("humid_tol") as u8,
            ..self.species[species].center
        };
        BeeStats {
            species,
            window,
            work_percent: value("work"),
            life_cycles: value("life"),
            drones: value("fecundity"),
        }
    }

    pub fn fallbacks(&self) -> Fallbacks {
        Fallbacks(
            self.species
                .iter()
                .filter_map(|s| Some((s.allele.clone(), s.fallback.clone()?)))
                .collect(),
        )
    }
}
