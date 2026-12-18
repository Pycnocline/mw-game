use serde::Deserialize;
use std::collections::BTreeSet;

pub type AlleleIx = u16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlleleDef {
    pub id: String,
    pub dominant: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocusDef {
    pub id: String,
    pub ordered: bool,
    pub alleles: Vec<AlleleDef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    pub kind: String,
    pub loci: Vec<LocusDef>,
}

#[derive(Deserialize)]
struct RawSchema {
    kind: String,
    loci: Vec<RawLocus>,
}

#[derive(Deserialize)]
struct RawLocus {
    id: String,
    #[serde(default)]
    ordered: bool,
    alleles: Vec<RawAllele>,
}

#[derive(Deserialize)]
struct RawAllele {
    id: String,
    dominant: bool,
    #[serde(alias = "order", alias = "rank", alias = "level", alias = "tier")]
    index: Option<usize>,
}

impl Schema {
    pub fn from_json(s: &str) -> Result<Schema, String> {
        let raw: RawSchema = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if raw.kind.is_empty() {
            return Err("empty schema kind".into());
        }
        let mut loci = Vec::new();
        let mut seen = BTreeSet::new();
        for locus in raw.loci {
            let id = locus.id;
            if id.is_empty() || !seen.insert(id.clone()) {
                return Err(format!("empty or duplicate locus '{id}'"));
            }
            if loci.len() >= 32 {
                return Err(format!("locus '{id}' exceeds the 32-locus limit"));
            }
            if locus.alleles.is_empty() {
                return Err(format!("locus '{id}' has no alleles"));
            }
            let mut alleles = Vec::new();
            let mut names = BTreeSet::new();
            for (i, a) in locus.alleles.into_iter().enumerate() {
                let name = a.id;
                if i >= 256 {
                    return Err(format!("{id}/{name} exceeds the 256-allele limit"));
                }
                if name.is_empty() || !names.insert(name.clone()) {
                    return Err(format!("empty or duplicate allele '{id}/{name}'"));
                }
                if locus.ordered && a.index.is_some_and(|n| n != i) {
                    return Err(format!("invalid index for {id}/{name}, expected {i}"));
                }
                alleles.push(AlleleDef {
                    id: name,
                    dominant: a.dominant,
                });
            }
            loci.push(LocusDef {
                id,
                ordered: locus.ordered,
                alleles,
            });
        }
        Ok(Self {
            kind: raw.kind,
            loci,
        })
    }

    pub fn locus(&self, id: &str) -> Option<usize> {
        self.loci.iter().position(|l| l.id == id)
    }

    pub fn allele(&self, locus: usize, id: &str) -> Option<AlleleIx> {
        let ix = self
            .loci
            .get(locus)?
            .alleles
            .iter()
            .position(|a| a.id == id)?;
        ix.try_into().ok()
    }
}
