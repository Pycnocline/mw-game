//! 实验个体的放入与取出。个体是蜂：基因组加性别；取样只读它，不消耗。
use super::{CultureView, Station};
use mw_husbandry::{bee_genome_bytes, bee_genome_from_hex, bee_schema};
use mw_runtime::sites::specimen::{Command, Specimens};

/// 个体槽上限。
pub(super) const SLOTS: usize = 256;

impl Station {
    /// `load queen|drone 十六进制基因组`。
    pub(super) fn load_specimen(&mut self, sex: &str, hex: &str) -> Result<(), String> {
        let female = match sex {
            "queen" => true,
            "drone" => false,
            _ => return Err("个体只分蜂王与雄蜂".into()),
        };
        if self.genomes.len() >= SLOTS {
            return Err("个体槽满".into());
        }
        self.genomes.push(bee_genome_from_hex(hex)?);
        self.female.push(female);
        Ok(())
    }
    /// 取出第一只：首字节是性别（1 为蜂王），其后是基因组字节。
    pub(super) fn eject_specimen(&mut self) -> Result<Vec<u8>, String> {
        if self.genomes.is_empty() {
            return Err("没有可取的个体".into());
        }
        let mut out = vec![u8::from(self.female.remove(0))];
        out.extend(bee_genome_bytes(&self.genomes.remove(0)));
        Ok(out)
    }
}

impl Station {
    /// 基因库里登记过的（位点，性状），按基因表顺序。
    pub(super) fn known(&self) -> Vec<(usize, u16)> {
        let s = self.r.schema;
        (0..s.loci.len())
            .flat_map(|i| (0..s.loci[i].alleles.len() as u16).map(move |a| (i, a)))
            .filter(|&(i, a)| self.bank.contains(s, i, a))
            .collect()
    }
    /// 当前选中的注入目标名（位点，性状）。
    pub(super) fn target(&self) -> Option<(String, String)> {
        let known = self.known();
        let &(i, a) = known.get(self.pick as usize % known.len().max(1))?;
        let locus = &self.r.schema.loci[i];
        Some((locus.id.clone(), locus.alleles[a as usize].id.clone()))
    }
    /// 换下一个注入目标。
    pub(super) fn next_target(&mut self) -> Result<(), String> {
        let n = self.known().len() as u32;
        if n == 0 {
            return Err("基因库里还没有性状".into());
        }
        self.pick = (self.pick + 1) % n;
        Ok(())
    }
    /// 把台上第一只送去改造：注入所选性状，或把某个耐性位点驯化一档。
    /// 开工即从个体槽取走，做完带着原来的性别放回；开不了工则原样留下。
    pub(super) fn rework(&mut self, locus: Option<&str>) -> Result<(), String> {
        let hex: String = self
            .genomes
            .first()
            .map(bee_genome_bytes)
            .ok_or("台上没有个体")?
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let female = self.female[0];
        match locus {
            Some(locus) => self.submit("acclimate", &[&hex, locus])?,
            None => {
                let (locus, allele) = self.target().ok_or("基因库里还没有性状")?;
                self.submit("inject", &[&hex, &locus, &allele])?;
            }
        }
        self.pending_female = female;
        self.genomes.remove(0);
        self.female.remove(0);
        Ok(())
    }
}

impl CultureView {
    /// 第一只个体的性别（蜂王为真）与十六进制基因组。
    pub fn specimen(&self) -> Option<(bool, String)> {
        let hex = bee_genome_bytes(self.genomes.first()?)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Some((*self.female.first()?, hex))
    }
}

/// 经站点宿主进出背包：放进个体槽，取出第一只。物品名与蜂场的个体物品一致。
impl Specimens for CultureView {
    fn specimen_take(&self, female: Option<bool>) -> Option<(&'static str, Vec<u8>, Command)> {
        let first = *self.female.first()?;
        if female.is_some_and(|f| f != first) {
            return None;
        }
        let item = if first { "bee_queen" } else { "bee_drone" };
        let data = mw_individual::encode(bee_schema(), self.genomes.first()?);
        Some((item, data, ("eject".into(), String::new())))
    }

    fn specimen_put(&self, item: &str, data: &[u8]) -> Option<Command> {
        let sex = match item {
            "bee_queen" => "queen",
            "bee_drone" => "drone",
            _ => return None,
        };
        if self.genomes.len() >= SLOTS {
            return None;
        }
        let genome = mw_individual::decode(data, bee_schema()).ok()?;
        let bytes = bee_genome_bytes(&genome);
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Some(("load".into(), format!("{sex} {hex}")))
    }
}
