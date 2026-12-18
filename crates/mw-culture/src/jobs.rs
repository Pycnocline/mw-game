use crate::recipes::valid_amounts;
use mw_genome::{
    force_mutate, inherit, inject, raise_ordered, sample_allele, template_genome, AlleleIx,
    GeneBank, Genome, KeyedRoller, Missing, MutationTable, Schema, SiteView, Template,
};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Incubate,
    Sample,
    Inject,
    Acclimate,
    Mutagen,
    Grow,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct JobSpec {
    pub kind: JobKind,
    pub duration_ms: u64,
    pub power_w: u32,
    pub inputs: Vec<(String, u32)>,
    #[serde(default)]
    pub byproducts: Vec<(String, u32)>,
    #[serde(default = "one")]
    pub steps: u32,
}
fn one() -> u32 {
    1
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct LabRules {
    pub specs: Vec<JobSpec>,
}
impl LabRules {
    pub fn from_json(s: &str) -> Result<Self, String> {
        let r: Self = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let mut kinds = BTreeSet::new();
        for job in &r.specs {
            if !kinds.insert(job.kind)
                || job.duration_ms == 0
                || job.steps == 0
                || (job.steps != 1 && job.kind != JobKind::Acclimate)
                || !valid_amounts(&job.inputs, 1)
                || !valid_amounts(&job.byproducts, 1)
            {
                return Err(format!("invalid job {:?}", job.kind));
            }
        }
        Ok(r)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    Incubate {
        strain: String,
    },
    Sample {
        genome: Genome,
        locus: usize,
    },
    Inject {
        genome: Genome,
        locus: usize,
        allele: AlleleIx,
    },
    Acclimate {
        genome: Genome,
        locus: usize,
    },
    Mutagen {
        mother: Genome,
        father: Genome,
    },
    Grow {
        template: Template,
        female: bool,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    Strain(String),
    Sample { locus: usize, allele: AlleleIx },
    Genome(Genome),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitErr {
    WrongDevice,
    QueueFull,
    NotRegistered(String),
    AtLimit,
    NoRow(Vec<(usize, Vec<Missing>)>),
}
pub struct Ctx<'a> {
    pub schema: &'a Schema,
    pub bank: &'a GeneBank,
    pub table: Option<&'a MutationTable>,
    pub site: &'a dyn SiteView,
}

impl Order {
    pub(crate) fn kind(&self) -> JobKind {
        match self {
            Self::Incubate { .. } => JobKind::Incubate,
            Self::Sample { .. } => JobKind::Sample,
            Self::Inject { .. } => JobKind::Inject,
            Self::Acclimate { .. } => JobKind::Acclimate,
            Self::Mutagen { .. } => JobKind::Mutagen,
            Self::Grow { .. } => JobKind::Grow,
        }
    }
    pub(crate) fn output(&self) -> &str {
        match self {
            Self::Incubate { strain } => strain,
            Self::Sample { .. } => "sample",
            Self::Grow { female: false, .. } => "base:bee_drone",
            Self::Grow { female: true, .. } | Self::Mutagen { .. } => "base:bee_princess",
            _ => "individual",
        }
    }

    pub(crate) fn validate(&self, c: &Ctx) -> Result<(), SubmitErr> {
        let s = c.schema;
        let valid = |g: &Genome| g.validate(s).map_err(|_| SubmitErr::WrongDevice);
        let registered = |i: usize, a: AlleleIx| {
            let l = s.loci.get(i).ok_or(SubmitErr::WrongDevice)?;
            let name = &l.alleles.get(a as usize).ok_or(SubmitErr::WrongDevice)?.id;
            if !c.bank.contains(s, i, a) {
                return Err(SubmitErr::NotRegistered(name.clone()));
            }
            Ok(())
        };
        match self {
            Self::Incubate { strain } => {
                if strain.is_empty() {
                    return Err(SubmitErr::WrongDevice);
                }
            }
            Self::Sample { genome, locus } => {
                valid(genome)?;
                if *locus >= s.loci.len() {
                    return Err(SubmitErr::WrongDevice);
                }
            }
            Self::Inject {
                genome,
                locus,
                allele,
            } => {
                valid(genome)?;
                registered(*locus, *allele)?;
            }
            Self::Acclimate { genome, locus } => {
                valid(genome)?;
                raise_ordered(s, &mut genome.clone(), *locus).map_err(|_| SubmitErr::AtLimit)?;
            }
            Self::Grow { template, .. } => {
                if template.kind != s.kind || template.picks.len() != s.loci.len() {
                    return Err(SubmitErr::WrongDevice);
                }
                for (i, &a) in template.picks.iter().enumerate() {
                    registered(i, a)?;
                }
            }
            Self::Mutagen { mother, father } => {
                valid(mother)?;
                valid(father)?;
                let t = c.table.ok_or_else(|| SubmitErr::NoRow(Vec::new()))?;
                if t.locus >= s.loci.len() {
                    return Err(SubmitErr::WrongDevice);
                }
                force_mutate(s, t, mother, father, c.site, &mut mother.clone())
                    .map_err(SubmitErr::NoRow)?;
            }
        }
        Ok(())
    }

    pub(crate) fn prepare(&self, c: &Ctx, mut roller: KeyedRoller) -> Result<Done, SubmitErr> {
        self.validate(c)?;
        let s = c.schema;
        Ok(match self {
            Self::Incubate { strain } => Done::Strain(strain.clone()),
            Self::Sample { genome, locus } => Done::Sample {
                locus: *locus,
                allele: sample_allele(s, genome, *locus),
            },
            Self::Inject {
                genome,
                locus,
                allele,
            } => {
                let mut g = genome.clone();
                inject(s, &mut g, *locus, *allele).map_err(|_| SubmitErr::WrongDevice)?;
                Done::Genome(g)
            }
            Self::Acclimate { genome, locus } => {
                let mut g = genome.clone();
                raise_ordered(s, &mut g, *locus).map_err(|_| SubmitErr::AtLimit)?;
                Done::Genome(g)
            }
            Self::Mutagen { mother, father } => {
                let mut g = inherit(s, mother, father, &mut roller);
                force_mutate(s, c.table.unwrap(), mother, father, c.site, &mut g)
                    .map_err(SubmitErr::NoRow)?;
                Done::Genome(g)
            }
            Self::Grow { template, .. } => Done::Genome(template_genome(s, template)),
        })
    }
}
