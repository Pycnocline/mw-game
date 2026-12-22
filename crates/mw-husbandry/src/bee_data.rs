//! 游戏内置的蜂种数据（`data/bees.json`）与蜂个体基因组的文本编码。
//!
//! 蜂箱和基因实验室用同一套：实验个体就是蜂个体。

use crate::BeeRules;
use mw_genome::{
    read_genome, write_genome, Dec, Enc, Fallbacks, Genome, MutationTable, RewriteLog, Schema,
};
use std::sync::OnceLock;

/// 内置蜂种数据原文。
pub const BEE_DATA: &str = include_str!("../data/bees.json");

fn rules() -> &'static BeeRules {
    static RULES: OnceLock<BeeRules> = OnceLock::new();
    RULES.get_or_init(|| BeeRules::from_json(BEE_DATA).expect("内置蜂数据应能解析"))
}

/// 蜂的基因表。
pub fn bee_schema() -> &'static Schema {
    &rules().schema
}

/// 蜂种突变表。
pub fn bee_mutations() -> &'static MutationTable {
    &rules().mutations
}

/// 蜂基因组的字节编码。
pub fn bee_genome_bytes(g: &Genome) -> Vec<u8> {
    let mut e = Enc::new();
    write_genome(&mut e, bee_schema(), g);
    e.finish()
}

/// 解析十六进制基因组，拒绝不合基因表的内容。
pub fn bee_genome_from_hex(hex: &str) -> Result<Genome, String> {
    let bad = || "基因组编码错误".to_owned();
    if hex.len() % 2 != 0 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| bad()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut d = Dec::new(&bytes);
    let schema = bee_schema();
    let g = read_genome(
        &mut d,
        schema,
        &Fallbacks::default(),
        &mut RewriteLog::default(),
    )?;
    d.finish()?;
    g.validate(schema)
        .map_err(|e| format!("基因组不合基因表 {e:?}"))?;
    Ok(g)
}
