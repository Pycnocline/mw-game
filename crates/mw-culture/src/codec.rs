use crate::{Done, JobKind, Lab, Order};
use mw_genome::{
    read_genome, write_genome, Dec, Enc, Fallbacks, Genome, RewriteLog, Schema, Template,
};
use serde_json::json;

pub(crate) fn version(d: &mut Dec) -> Result<(), String> {
    if d.u8()? != 1 {
        return Err("unsupported record version".into());
    }
    Ok(())
}
pub(crate) fn flag(d: &mut Dec) -> Result<bool, String> {
    match d.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("invalid flag".into()),
    }
}

const KINDS: [JobKind; 6] = [
    JobKind::Incubate,
    JobKind::Sample,
    JobKind::Inject,
    JobKind::Acclimate,
    JobKind::Mutagen,
    JobKind::Grow,
];
fn schema_record(s: &Schema) -> String {
    let loci = s
        .loci
        .iter()
        .map(|l| {
            let alleles = l
                .alleles
                .iter()
                .map(|a| json!({"id":a.id,"dominant":a.dominant}))
                .collect::<Vec<_>>();
            json!({"id":l.id,"ordered":l.ordered,"alleles":alleles})
        })
        .collect::<Vec<_>>();
    json!({"kind":s.kind,"loci":loci}).to_string()
}

fn write_order(e: &mut Enc, s: &Schema, o: &Order) {
    match o {
        Order::Incubate { strain } => {
            e.str(strain);
        }
        Order::Sample { genome, locus } | Order::Acclimate { genome, locus } => {
            write_genome(e, s, genome);
            e.u8(*locus as u8);
        }
        Order::Inject {
            genome,
            locus,
            allele,
        } => {
            write_genome(e, s, genome);
            e.u8(*locus as u8).u16(*allele);
        }
        Order::Mutagen { mother, father } => {
            write_genome(e, s, mother);
            write_genome(e, s, father);
        }
        Order::Grow { template, female } => {
            e.u8(u8::from(*female));
            for &a in &template.picks {
                e.u16(a);
            }
        }
    }
}

fn genome(d: &mut Dec, s: &Schema) -> Result<Genome, String> {
    read_genome(d, s, &Fallbacks::default(), &mut RewriteLog::default())
}
fn locus(d: &mut Dec, s: &Schema) -> Result<usize, String> {
    let i = d.u8()? as usize;
    if i >= s.loci.len() {
        return Err("invalid locus".into());
    }
    Ok(i)
}
fn allele(d: &mut Dec, s: &Schema, i: usize) -> Result<u16, String> {
    let n = d.u16()?;
    if n as usize >= s.loci[i].alleles.len() {
        return Err("invalid allele".into());
    }
    Ok(n)
}
fn read_order(d: &mut Dec, s: &Schema, kind: JobKind) -> Result<Order, String> {
    Ok(match kind {
        JobKind::Incubate => Order::Incubate {
            strain: d.str()?.to_owned(),
        },
        JobKind::Sample => Order::Sample {
            genome: genome(d, s)?,
            locus: locus(d, s)?,
        },
        JobKind::Acclimate => Order::Acclimate {
            genome: genome(d, s)?,
            locus: locus(d, s)?,
        },
        JobKind::Inject => {
            let genome = genome(d, s)?;
            let locus = locus(d, s)?;
            Order::Inject {
                genome,
                locus,
                allele: allele(d, s, locus)?,
            }
        }
        JobKind::Mutagen => Order::Mutagen {
            mother: genome(d, s)?,
            father: genome(d, s)?,
        },
        JobKind::Grow => {
            let female = flag(d)?;
            let picks = (0..s.loci.len())
                .map(|i| allele(d, s, i))
                .collect::<Result<_, _>>()?;
            Order::Grow {
                template: Template {
                    kind: s.kind.clone(),
                    picks,
                },
                female,
            }
        }
    })
}

impl Lab {
    pub fn encode(&self, e: &mut Enc) {
        let code = KINDS.iter().position(|k| *k == self.kind).unwrap();
        e.u8(1)
            .u8(code as u8)
            .u64(self.id)
            .u64(self.seed)
            .u32(self.max_queue)
            .u64(self.at)
            .u64(self.serial)
            .u32(self.step)
            .u32(self.paid as u32)
            .u64(self.remaining)
            .u32(self.queue.len() as u32);
        if let Some(s) = &self.schema {
            e.str(&schema_record(s));
            for o in &self.queue {
                write_order(e, s, o);
            }
            e.u8(u8::from(self.result.is_some()));
            match &self.result {
                Some(Done::Strain(id)) => {
                    e.str(id);
                }
                Some(Done::Sample { locus, allele }) => {
                    e.u8(*locus as u8).u16(*allele);
                }
                Some(Done::Genome(g)) => write_genome(e, s, g),
                None => (),
            }
        }
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let kind = *KINDS.get(d.u8()? as usize).ok_or("unknown job kind")?;
        let mut lab = Self::new(kind, d.u64()?, d.u64()?, d.u32()?);
        lab.at = d.u64()?;
        lab.serial = d.u64()?;
        lab.step = d.u32()?;
        lab.paid = d.u32()? as usize;
        lab.remaining = d.u64()?;
        let n = d.u32()?;
        if n > lab.max_queue {
            return Err("overfilled queue".into());
        }
        if n > 0 {
            let s = Schema::from_json(d.str()?)?;
            for _ in 0..n {
                lab.queue.push_back(read_order(d, &s, kind)?);
            }
            if flag(d)? {
                lab.result = Some(match kind {
                    JobKind::Incubate => Done::Strain(d.str()?.to_owned()),
                    JobKind::Sample => {
                        let locus = locus(d, &s)?;
                        Done::Sample {
                            locus,
                            allele: allele(d, &s, locus)?,
                        }
                    }
                    _ => Done::Genome(genome(d, &s)?),
                });
            }
            lab.schema = Some(s);
        }
        if (lab.step != 0 || lab.remaining != 0) != lab.result.is_some()
            || lab.paid > 0 && n == 0
            || lab.step == u32::MAX
        {
            return Err("invalid job progress".into());
        }
        Ok(lab)
    }
}
