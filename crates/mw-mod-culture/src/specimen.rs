//! 实验个体的放入与取出。个体是蜂：基因组加性别；取样只读它，不消耗。
use super::{CultureView, Station};
use mw_husbandry::{bee_genome_bytes, bee_genome_from_hex};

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
