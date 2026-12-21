use crate::{orbital::ClumpType, validate_tables};
use serde::Deserialize;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableError(pub String);

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for TableError {}

pub type Part = (String, u32);

/// 没有写 `outcrop_count` 的矿床的露头列数（待平衡）。
pub const DEFAULT_OUTCROP_COLUMNS: u32 = 4;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    pub id: String,
    pub weight: u32,
    pub y: (i64, i64),
    pub radius: i64,
    pub main: Part,
    pub companions: Vec<Part>,
    pub trace: Option<Part>,
    pub root: u8,
    /// 地表露头方块名（不含前缀）。缺省时由主矿推出：基础矿用各自的露头，其余用通用露头。
    #[serde(default)]
    pub outcrop: Option<String>,
    /// 每个矿床的露头列数（待平衡），缺省 4。
    #[serde(default)]
    pub outcrop_count: Option<u32>,
}

impl Kind {
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        std::iter::once(&self.main)
            .chain(&self.companions)
            .chain(&self.trace)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bands<T> {
    pub shallow: T,
    pub mid: T,
    pub deep: T,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scatter {
    pub trace: String,
    pub counts: Bands<u32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fluids {
    pub weights: Vec<Part>,
    pub empty: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionTable {
    pub region: String,
    pub pass_level: Option<u8>,
    pub bands: Bands<(i64, i64)>,
    pub kinds: Vec<Kind>,
    pub specialty: Vec<String>,
    pub scatter: Option<Scatter>,
    pub fluids: Fluids,
    /// 岛体由另一阶段生成，只在此保留其矿根编号。
    #[serde(default)]
    pub reserved_roots: Vec<u8>,
    #[serde(default)]
    pub clumps: Vec<ClumpType>,
}

impl RegionTable {
    pub(crate) fn name(&self) -> &str {
        match self.region.as_str() {
            "home" => "本土",
            "near" => "近外域",
            "far" => "远外域",
            "deep" => "深外域",
            "reef" => "浮礁带",
            "belt" => "碎石带",
            other => other,
        }
    }

    pub(crate) fn salt(&self) -> u32 {
        let i = match self.region.as_str() {
            "home" => 0,
            "near" => 1,
            "far" => 2,
            "deep" => 3,
            "reef" => 4,
            "belt" => 5,
            _ => 6,
        };
        0x4f52_0000 + i * 256
    }

    pub(crate) fn check(&self) -> Result<(), TableError> {
        check(std::slice::from_ref(self))
    }
}

fn check(tables: &[RegionTable]) -> Result<(), TableError> {
    let errors = validate_tables(tables);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(TableError(errors.join("；")))
    }
}

/// 文件里的材料名与方块名都不含命名空间前缀。
pub fn parse_table(json: &str) -> Result<RegionTable, TableError> {
    let table: RegionTable = serde_json::from_str(json).map_err(|e| TableError(e.to_string()))?;
    table.check()?;
    Ok(table)
}

pub(crate) const BELT: &str = include_str!("../data/regions/belt.json");

pub fn builtin_tables() -> Result<Vec<RegionTable>, TableError> {
    let all = [
        include_str!("../data/regions/home.json"),
        include_str!("../data/regions/near.json"),
        include_str!("../data/regions/far.json"),
        include_str!("../data/regions/deep.json"),
        include_str!("../data/regions/reef.json"),
        BELT,
    ]
    .into_iter()
    .map(parse_table)
    .collect::<Result<Vec<_>, _>>()?;
    check(&all)?;
    Ok(all)
}
