//! 带基因组的个体物品：种子、幼体、样本载体共用的附加数据约定。
//!
//! 个体就是一件普通物品加一条附加数据 [`INDIVIDUAL_KEY`]，内容是 `mw-genome` 的
//! 版本化基因组字节（含基因表种类、按名字写位点与等位，不依赖编号顺序）。
//! 农场、蜂场、基因实验室只经本包读写，不各自约定键名或字节格式。
//! 本包不持有状态，不依赖宿主、窗口或网络。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

use mw_genome::{read_genome, write_genome, Dec, Enc, Fallbacks, Genome, RewriteLog, Schema};
use mw_items::{ItemRegistry, ItemStack};

/// 个体基因组在物品附加数据里的键名。
pub const INDIVIDUAL_KEY: &str = "individual.genome";

/// 个体附加数据的字节编码，与 [`attach`] 写进物品的一致。
pub fn encode(schema: &Schema, genome: &Genome) -> Vec<u8> {
    let mut e = Enc::new();
    write_genome(&mut e, schema, genome);
    e.finish()
}

/// [`encode`] 的逆；种类不符、数据损坏或不合基因表时返回错误。
pub fn decode(bytes: &[u8], schema: &Schema) -> Result<Genome, String> {
    let mut d = Dec::new(bytes);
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

/// 给物品写入个体基因组，返回新堆（原堆不变）。基因组不合基因表时拒绝。
pub fn attach(
    reg: &ItemRegistry,
    stack: ItemStack,
    schema: &Schema,
    genome: &Genome,
) -> Result<ItemStack, String> {
    genome
        .validate(schema)
        .map_err(|e| format!("基因组不合基因表 {e:?}"))?;
    let mut e = Enc::new();
    write_genome(&mut e, schema, genome);
    Ok(reg.with_entry(stack, INDIVIDUAL_KEY, Some(e.finish())))
}

/// 去掉个体数据，例如取样消耗个体后留下的空载体。
pub fn strip(reg: &ItemRegistry, stack: ItemStack) -> ItemStack {
    reg.with_entry(stack, INDIVIDUAL_KEY, None)
}

/// 这件物品是否带个体基因组。
pub fn is_individual(reg: &ItemRegistry, stack: ItemStack) -> bool {
    reg.entry(stack, INDIVIDUAL_KEY).is_some()
}

/// 只看基因表种类（如 "bee"、"crop"），不解析基因组；没有个体数据或数据损坏返回 `None`。
pub fn kind(reg: &ItemRegistry, stack: ItemStack) -> Option<String> {
    let bytes = reg.entry(stack, INDIVIDUAL_KEY)?;
    let mut d = Dec::new(&bytes);
    d.u8().ok()?;
    d.str().ok().map(str::to_owned)
}

/// 按基因表读出个体基因组。没有个体数据返回 `Ok(None)`；种类不符或数据损坏返回错误。
pub fn read(
    reg: &ItemRegistry,
    stack: ItemStack,
    schema: &Schema,
) -> Result<Option<Genome>, String> {
    let Some(bytes) = reg.entry(stack, INDIVIDUAL_KEY) else {
        return Ok(None);
    };
    let mut d = Dec::new(&bytes);
    let g = read_genome(
        &mut d,
        schema,
        &Fallbacks::default(),
        &mut RewriteLog::default(),
    )?;
    d.finish()?;
    g.validate(schema)
        .map_err(|e| format!("基因组不合基因表 {e:?}"))?;
    Ok(Some(g))
}
