use std::collections::BTreeSet;

use crate::{AlleleIx, Dec, Enc, Gene, Genome, Schema};

type Entry = (String, String, String);
const BANK_VERSION: u8 = 1;

fn entry(s: &Schema, locus: usize, a: AlleleIx) -> Option<Entry> {
    let def = s.loci.get(locus)?;
    let name = &def.alleles.get(usize::from(a))?.id;
    Some((s.kind.clone(), def.id.clone(), name.clone()))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeneBank {
    entries: BTreeSet<Entry>,
}

impl GeneBank {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, s: &Schema, locus: usize, a: AlleleIx) -> bool {
        entry(s, locus, a).is_some_and(|key| self.entries.insert(key))
    }

    pub fn contains(&self, s: &Schema, locus: usize, a: AlleleIx) -> bool {
        entry(s, locus, a).is_some_and(|key| self.entries.contains(&key))
    }

    pub fn progress(&self, s: &Schema) -> (u32, u32) {
        let total = s.loci.iter().map(|l| l.alleles.len() as u32).sum();
        let known = self
            .entries
            .iter()
            .filter(|(kind, id, a)| {
                *kind == s.kind && s.locus(id).and_then(|i| s.allele(i, a)).is_some()
            })
            .count();
        (known as u32, total)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new();
        e.u8(BANK_VERSION).u32(
            self.entries
                .len()
                .try_into()
                .expect("bank exceeds u32 size"),
        );
        for (kind, id, a) in &self.entries {
            e.str(kind).str(id).str(a);
        }
        e.finish()
    }

    /// Structural decode for callers that have not yet loaded the active schemas.
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Dec::new(b);
        if d.u8()? != BANK_VERSION {
            return Err("unknown gene bank version".into());
        }
        let mut bank = Self::new();
        for _ in 0..d.u32()? {
            let (kind, id, a) = (d.str()?, d.str()?, d.str()?);
            if kind.is_empty() || id.is_empty() || a.is_empty() {
                return Err("empty gene bank key".into());
            }
            if !bank.entries.insert((kind.into(), id.into(), a.into())) {
                return Err(format!("duplicate entry {kind}/{id}/{a}"));
            }
        }
        d.finish()?;
        Ok(bank)
    }

    /// Decode against the full set of active schemas, counting retired entries.
    pub fn decode_for(b: &[u8], schemas: &[Schema]) -> Result<(Self, u32), String> {
        let mut bank = Self::decode(b)?;
        let count = bank.entries.len();
        bank.entries.retain(|(kind, id, a)| {
            schemas
                .iter()
                .any(|s| *kind == s.kind && s.locus(id).and_then(|i| s.allele(i, a)).is_some())
        });
        let dropped = (count - bank.entries.len()) as u32;
        Ok((bank, dropped))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pub kind: String,
    pub picks: Vec<AlleleIx>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    NotPicked(String),
    NotRegistered(String),
}

pub fn build_template(
    s: &Schema,
    bank: &GeneBank,
    picks: &[Option<AlleleIx>],
) -> Result<Template, Vec<Gap>> {
    let mut gaps = Vec::new();
    let mut values = Vec::new();
    for (i, locus) in s.loci.iter().enumerate() {
        match picks.get(i).copied().flatten() {
            None => gaps.push(Gap::NotPicked(locus.id.clone())),
            Some(a) if !bank.contains(s, i, a) => gaps.push(Gap::NotRegistered(locus.id.clone())),
            Some(a) => values.push(a),
        }
    }
    if !gaps.is_empty() {
        return Err(gaps);
    }
    Ok(Template {
        kind: s.kind.clone(),
        picks: values,
    })
}

/// The template must have been built for this schema.
pub fn template_genome(s: &Schema, t: &Template) -> Genome {
    assert_eq!(t.kind, s.kind);
    assert_eq!(t.picks.len(), s.loci.len());
    let genes = t.picks.iter().copied().map(Gene::pure).collect();
    let identified = ((1u64 << s.loci.len()) - 1) as u32;
    Genome { genes, identified }
}
