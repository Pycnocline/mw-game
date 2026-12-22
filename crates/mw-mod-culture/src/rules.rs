//! 以稳定名称查询配方和遗传位点，交由规则库校验实验条件。
//!
//! 基因表与突变表就是蜂的那一套（[`mw_husbandry::bee_schema`]），实验个体即蜂个体，
//! 命令里的个体用十六进制基因组表示，与个体物品读出的文本一致。
use mw_culture::{Ctx, JobKind, LabRules, Order, VatRules};
use mw_genome::{Climate, GeneBank, MutationTable, Schema, SiteView, Template};
use mw_husbandry::{bee_genome_from_hex as genome, bee_mutations, bee_schema};
use std::sync::OnceLock;
pub(super) struct Rules {
    pub vat: VatRules,
    pub lab: LabRules,
    pub schema: &'static Schema,
    table: &'static MutationTable,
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
            Ok(Self {
                schema: bee_schema(),
                table: bee_mutations(),
                vat: VatRules::from_json(include_str!("../data/strains.json"))?,
                lab: LabRules::from_json(include_str!("../data/jobs.json"))?,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
    }
    pub fn ctx<'a>(&'a self, bank: &'a GeneBank) -> Ctx<'a> {
        Ctx {
            schema: self.schema,
            bank,
            table: Some(self.table),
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
    pub fn order(&self, op: &str, args: &[&str]) -> Result<(JobKind, Order), String> {
        let locus = |name: &str| self.schema.locus(name).ok_or("未知位点");
        let allele = |i: usize, name: &str| self.schema.allele(i, name).ok_or("未知性状");
        Ok(match (op, args) {
            ("incubate", [key]) => (
                JobKind::Incubate,
                Order::Incubate {
                    strain: self.strain(key)?.into(),
                },
            ),
            ("sample", [g, l]) => (
                JobKind::Sample,
                Order::Sample {
                    genome: genome(g)?,
                    locus: locus(l)?,
                },
            ),
            ("inject", [g, l, a]) => {
                let i = locus(l)?;
                (
                    JobKind::Inject,
                    Order::Inject {
                        genome: genome(g)?,
                        locus: i,
                        allele: allele(i, a)?,
                    },
                )
            }
            ("acclimate", [g, l]) => (
                JobKind::Acclimate,
                Order::Acclimate {
                    genome: genome(g)?,
                    locus: locus(l)?,
                },
            ),
            ("mutagen", [mother, father]) => (
                JobKind::Mutagen,
                Order::Mutagen {
                    mother: genome(mother)?,
                    father: genome(father)?,
                },
            ),
            // 模板按基因表位点顺序各给一个性状，末尾是性别。
            ("grow", [picks @ .., f]) if picks.len() == self.schema.loci.len() => {
                let picks = picks
                    .iter()
                    .enumerate()
                    .map(|(i, name)| allele(i, name))
                    .collect::<Result<Vec<_>, _>>()?;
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
