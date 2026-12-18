//! 以稳定名称查询配方和遗传位点，交由规则库校验实验条件。
use mw_culture::{Ctx, JobKind, LabRules, Order, VatRules};
use mw_genome::{Climate, Gene, GeneBank, Genome, MutationTable, Schema, SiteView, Template};
use std::sync::OnceLock;
pub(super) struct Rules {
    pub vat: VatRules,
    pub lab: LabRules,
    pub schema: Schema,
    table: MutationTable,
}
impl SiteView for Rules {
    fn climate(&self) -> Climate {
        Climate { temp: 3, humid: 1 }
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "plain"
    }
}
impl Rules {
    pub fn get() -> Result<&'static Self, String> {
        static R: OnceLock<Result<Rules, String>> = OnceLock::new();
        R.get_or_init(|| {
            let schema = Schema::from_json(include_str!("../data/schema.json"))?;
            let table = MutationTable::from_json(&schema, include_str!("../data/rows.json"))?;
            Ok(Self {
                schema,
                table,
                vat: VatRules::from_json(include_str!("../data/strains.json"))?,
                lab: LabRules::from_json(include_str!("../data/jobs.json"))?,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
    }
    pub fn ctx<'a>(&'a self, bank: &'a GeneBank) -> Ctx<'a> {
        Ctx {
            schema: &self.schema,
            bank,
            table: Some(&self.table),
            site: self,
        }
    }
    pub fn strain(&self, key: &str) -> Result<&str, String> {
        self.vat
            .strains
            .iter()
            .find(|d| d.id == key)
            .map(|d| d.id.as_str())
            .ok_or("菌种不存在".into())
    }
    pub fn input(&self, id: &str) -> bool {
        self.vat
            .strains
            .iter()
            .any(|d| d.recipe.inputs.iter().any(|(k, _)| k == id))
            || self
                .lab
                .specs
                .iter()
                .any(|d| d.inputs.iter().any(|(k, _)| k == id))
    }
    fn genes(&self, keys: &[&str]) -> Result<Genome, String> {
        let genes = keys
            .iter()
            .enumerate()
            .map(|(i, k)| self.schema.allele(i, k).map(Gene::pure).ok_or("未知性状"))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Genome {
            genes,
            identified: 7,
        })
    }
    pub fn order(&self, op: &str, args: &[&str]) -> Result<(JobKind, Order), String> {
        let locus = |name: &str| self.schema.locus(name).ok_or("未知位点");
        Ok(match (op, args) {
            ("incubate", [key]) => (
                JobKind::Incubate,
                Order::Incubate {
                    strain: self.strain(key)?.into(),
                },
            ),
            ("sample", [s, w, t, l]) => (
                JobKind::Sample,
                Order::Sample {
                    genome: self.genes(&[s, w, t])?,
                    locus: locus(l)?,
                },
            ),
            ("inject", [s, w, t, l, a]) => {
                let i = locus(l)?;
                (
                    JobKind::Inject,
                    Order::Inject {
                        genome: self.genes(&[s, w, t])?,
                        locus: i,
                        allele: self.schema.allele(i, a).ok_or("未知性状")?,
                    },
                )
            }
            ("acclimate", [_, _, _]) => (
                JobKind::Acclimate,
                Order::Acclimate {
                    genome: self.genes(args)?,
                    locus: locus("temp_tol")?,
                },
            ),
            ("mutagen", [_, _, _, _, _, _]) => (
                JobKind::Mutagen,
                Order::Mutagen {
                    mother: self.genes(&args[..3])?,
                    father: self.genes(&args[3..])?,
                },
            ),
            ("grow", [s, w, t, f]) => {
                let picks = self
                    .genes(&[s, w, t])?
                    .genes
                    .into_iter()
                    .map(|g| g.first)
                    .collect();
                (
                    JobKind::Grow,
                    Order::Grow {
                        template: Template {
                            kind: self.schema.kind.clone(),
                            picks,
                        },
                        female: mw_runtime::sites::parse(f)?,
                    },
                )
            }
            _ => return Err("实验命令或参数错误".into()),
        })
    }
}
