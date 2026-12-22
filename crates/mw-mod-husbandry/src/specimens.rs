//! 蜂箱后代经站点宿主进出背包。
use crate::{HusbandrySnapshot, DRONE_ITEM, QUEEN_ITEM};
use mw_husbandry::{bee_genome_bytes, bee_schema};
use mw_runtime::sites::specimen::{Command, Specimens};

fn role(female: bool) -> &'static str {
    if female {
        "queen"
    } else {
        "drone"
    }
}

impl Specimens for HusbandrySnapshot {
    fn specimen_take(&self, female: Option<bool>) -> Option<(&'static str, Vec<u8>, Command)> {
        let (f, genome) = self
            .offspring
            .iter()
            .find(|p| female.is_none_or(|f| p.0 == f))?;
        let item = if *f { QUEEN_ITEM } else { DRONE_ITEM };
        let data = mw_individual::encode(bee_schema(), genome);
        Some((item, data, ("bees".into(), format!("take {}", role(*f)))))
    }

    fn specimen_put(&self, item: &str, data: &[u8]) -> Option<Command> {
        let female = match item {
            QUEEN_ITEM => true,
            DRONE_ITEM => false,
            _ => return None,
        };
        if self.free == 0 {
            return None;
        }
        let genome = mw_individual::decode(data, bee_schema()).ok()?;
        let bytes = bee_genome_bytes(&genome);
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Some(("bees".into(), format!("put {} {hex}", role(female))))
    }
}
