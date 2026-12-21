//! 蜂的个体物品：后代从蜂箱取出成 `bee_queen`（母）或 `bee_drone`（雄）物品，带基因组的物品也能放回。
//!
//! 附加数据经 `mw-individual` 读写，基因表即本包的 `data/bees.json`（种类 `bee`），见 [`bee_schema`]。
//! 站点命令：`bees take queen|drone` 返回基因组字节并让出一格仓位；
//! `bees put queen|drone 十六进制基因组` 占一格仓位、进后代列表，之后可 `breed`。
//! 工业蜂场的后代列表独立，内部命令为 `apiary bees ...`。
use crate::HusbandrySystem;
use mw_genome::{read_genome, write_genome, Dec, Enc, Fallbacks, Genome, RewriteLog, Schema};
use mw_husbandry::BeeRules;
use mw_items::{ItemRegistry, ItemStack};
use std::sync::OnceLock;

/// 母蜂个体的物品键。
pub const QUEEN_ITEM: &str = "bee_queen";
/// 雄蜂个体的物品键。
pub const DRONE_ITEM: &str = "bee_drone";

/// 蜂的基因表。实验室等其他宿主读写蜂个体时用同一张。
pub fn bee_schema() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        BeeRules::from_json(include_str!("../data/bees.json"))
            .expect("内置蜂数据应能解析")
            .schema
    })
}

fn encode_genome(g: &Genome) -> Vec<u8> {
    let mut e = Enc::new();
    write_genome(&mut e, bee_schema(), g);
    e.finish()
}

fn decode_genome(bytes: &[u8]) -> Result<Genome, String> {
    let mut d = Dec::new(bytes);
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

/// `bees take` 的返回字节做成一件个体物品。
pub fn bee_item(items: &ItemRegistry, female: bool, bytes: &[u8]) -> Result<ItemStack, String> {
    let key = if female { QUEEN_ITEM } else { DRONE_ITEM };
    let id = items.id(key).ok_or_else(|| format!("物品表缺 {key}"))?;
    let genome = decode_genome(bytes)?;
    mw_individual::attach(items, ItemStack::new(id, 1), bee_schema(), &genome)
}

/// 读一件蜂个体物品，返回是否母蜂与 `bees put` 用的十六进制基因组。
pub fn bee_from_item(items: &ItemRegistry, stack: ItemStack) -> Result<(bool, String), String> {
    let female = if items.id(QUEEN_ITEM) == Some(stack.item) {
        true
    } else if items.id(DRONE_ITEM) == Some(stack.item) {
        false
    } else {
        return Err("不是蜂".into());
    };
    let genome = mw_individual::read(items, stack, bee_schema())?.ok_or("这只蜂没有个体数据")?;
    let mut hex = String::new();
    for b in encode_genome(&genome) {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok((female, hex))
}

fn unhex(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("基因组编码错误".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| "基因组编码错误".into()))
        .collect()
}

fn female(kind: &str) -> Result<bool, String> {
    match kind {
        "queen" => Ok(true),
        "drone" => Ok(false),
        _ => Err("应为 queen 或 drone".into()),
    }
}

impl HusbandrySystem {
    /// 处理 `bees ...` 与 `apiary bees ...`；不属于个体存取的命令返回 `Ok(None)`。
    pub(crate) fn apply_bees(&mut self, args: &[&str]) -> Result<Option<Vec<u8>>, String> {
        let (industrial, rest) = match args {
            ["bees", rest @ ..] => (false, rest),
            ["apiary", "bees", rest @ ..] => (true, rest),
            _ => return Ok(None),
        };
        let list = if industrial {
            &mut self.apiary.offspring
        } else {
            &mut self.offspring
        };
        match rest {
            ["take", kind] => {
                let want = female(kind)?;
                let at = list
                    .iter()
                    .position(|p| p.0 == want)
                    .ok_or("没有这样的后代")?;
                let genome = list.remove(at).1;
                self.free += 1;
                self.hive_stalled = false;
                Ok(Some(encode_genome(&genome)))
            }
            ["put", kind, hex] => {
                let female = female(kind)?;
                let genome = decode_genome(&unhex(hex)?)?;
                self.free = self.free.checked_sub(1).ok_or("蜂箱仓位已满")?;
                list.push((female, genome));
                Ok(Some(vec![]))
            }
            _ => Err("未知个体命令".into()),
        }
    }
}
