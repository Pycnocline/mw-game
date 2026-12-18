use crate::{purpose, AlleleIx, Cond, Gene, Genome, Missing, Roller, Schema, SiteView, ROLL_RANGE};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutationRule {
    pub parents: (AlleleIx, AlleleIx),
    pub result: AlleleIx,
    pub chance: u16,
    pub conds: Vec<Cond>,
}

impl MutationRule {
    pub fn matches(&self, pair: (AlleleIx, AlleleIx)) -> bool {
        self.parents == pair || self.parents == (pair.1, pair.0)
    }

    pub fn missing(&self, site: &dyn SiteView) -> Vec<Missing> {
        self.conds.iter().filter_map(|c| c.missing(site)).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutationTable {
    pub locus: usize,
    pub rules: Vec<MutationRule>,
}

#[derive(Deserialize)]
struct Input {
    locus: String,
    rules: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    parents: (String, String),
    result: String,
    chance: u16,
    #[serde(default)]
    conds: Vec<Cond>,
}

impl MutationTable {
    pub fn from_json(s: &Schema, json: &str) -> Result<Self, String> {
        let input: Input = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let id = input.locus;
        let locus = s
            .locus(&id)
            .ok_or_else(|| format!("unknown locus '{id}'"))?;
        let mut rules = Vec::new();
        for (i, row) in input.rules.into_iter().enumerate() {
            // The stable purpose includes a 16-bit row index.
            if i > u16::MAX as usize || row.chance > ROLL_RANGE {
                return Err(format!("invalid row index or chance at {id}/{i}"));
            }
            if let Some(c) = row.conds.iter().find(|c| !c.valid()) {
                return Err(format!("invalid threshold at {id}/{i}: {c:?}"));
            }
            if row
                .conds
                .iter()
                .filter(|c| matches!(c, Cond::Fluid { .. }))
                .count()
                > 1
            {
                return Err(format!("multiple fluid costs at {id}/{i}"));
            }
            let resolve = |a: &str| {
                s.allele(locus, a)
                    .ok_or_else(|| format!("unknown allele {id}/{a} at row {i}"))
            };
            rules.push(MutationRule {
                parents: (resolve(&row.parents.0)?, resolve(&row.parents.1)?),
                result: resolve(&row.result)?,
                chance: row.chance,
                conds: row.conds,
            });
        }
        Ok(Self { locus, rules })
    }

    fn parents(&self, s: &Schema, mother: &Genome, father: &Genome) -> (AlleleIx, AlleleIx) {
        (
            mother.expressed(s, self.locus),
            father.expressed(s, self.locus),
        )
    }

    fn select(
        &self,
        pair: (AlleleIx, AlleleIx),
        site: &dyn SiteView,
        mut rolls: Option<&mut dyn Roller>,
    ) -> MutateReport {
        let mut report = MutateReport::default();
        for (i, rule) in self.rules.iter().enumerate() {
            if !rule.matches(pair) {
                continue;
            }
            let missing = rule.missing(site);
            if !missing.is_empty() {
                report.blocked.push((i, missing));
                continue;
            }
            if let Some(r) = rolls.as_mut() {
                let value = r.next(purpose::mutate(i as u16));
                report.rolled.push((i, value));
                if value >= rule.chance {
                    continue;
                }
            }
            report.hit = Some(i);
            report.fluid = rule.conds.iter().find_map(|c| match c {
                Cond::Fluid { name, micro } => Some((name.clone(), *micro)),
                _ => None,
            });
            break;
        }
        report
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MutateReport {
    pub hit: Option<usize>,
    pub fluid: Option<(String, u32)>,
    pub blocked: Vec<(usize, Vec<Missing>)>,
    pub rolled: Vec<(usize, u16)>,
}

pub fn mutate_rows(
    t: &MutationTable,
    pair: (AlleleIx, AlleleIx),
    site: &dyn SiteView,
    r: &mut dyn Roller,
) -> MutateReport {
    t.select(pair, site, Some(r))
}

pub fn mutate_child(
    s: &Schema,
    t: &MutationTable,
    mother: &Genome,
    father: &Genome,
    site: &dyn SiteView,
    r: &mut dyn Roller,
    child: &mut Genome,
) -> MutateReport {
    let report = mutate_rows(t, t.parents(s, mother, father), site, r);
    if let Some(i) = report.hit {
        child.genes[t.locus].first = t.rules[i].result;
    }
    report
}

pub fn force_mutate(
    s: &Schema,
    t: &MutationTable,
    mother: &Genome,
    father: &Genome,
    site: &dyn SiteView,
    child: &mut Genome,
) -> Result<usize, Vec<(usize, Vec<Missing>)>> {
    let report = t.select(t.parents(s, mother, father), site, None);
    let i = report.hit.ok_or(report.blocked)?;
    child.genes[t.locus] = Gene::pure(t.rules[i].result);
    Ok(i)
}
