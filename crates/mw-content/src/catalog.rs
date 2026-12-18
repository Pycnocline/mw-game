//! 内容登记册只描述设计清单，独立于配方加载和游戏内的注册表。
//! 每个展开 id 只能有一个登记方。使用 [Entry::owner_for] 查询引用归属。
mod check;
mod expand;

pub use check::check;
pub use expand::expand;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

/// 每份数据文件最多的条目数。
pub const MAX_BATCH: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Block,
    Item,
    Fluid,
    Material,
    Entity,
    Data,
    Trigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    First,
    Later,
    Skip,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub file: String,
    pub section: String,
    pub listed_as: String,
    pub ids: Vec<String>,
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub tier: Option<String>,
    pub role: String,
    pub origin: String,
    pub phase: Phase,
    #[serde(default)]
    pub existing: Vec<String>,
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub alias_of: Option<String>,
    #[serde(default)]
    pub skip_reason: Option<String>,
    #[serde(default)]
    pub design_pending: bool,
    /// 补充同一条目数字的其他清单文件名，省略扩展名。
    #[serde(default)]
    pub merged_from: Vec<String>,
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
}

impl Entry {
    /// 仅部分档位或变体来自另一类时，按展开后的完整 id 指定其登记方。
    /// 返回 None 表示本类登记。引用条目不重复登记。
    pub fn owner_for(&self, id: &str) -> Option<&str> {
        self.attrs
            .get(&format!("owner:{id}"))
            .map(String::as_str)
            .or(self.owner.as_deref())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogFile {
    pub catalog: String,
    pub batch: u32,
    pub sources: Vec<String>,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    Parse(String),
    TooMany {
        catalog: String,
        batch: u32,
        n: usize,
    },
    BadId {
        id: String,
    },
    Duplicate {
        id: String,
        first: String,
        second: String,
    },
    SkipWithoutReason {
        id: String,
    },
    ReasonWithoutSkip {
        id: String,
    },
    ExistingMismatch {
        id: String,
        expected: bool,
    },
    DanglingRef {
        id: String,
        target: String,
    },
}

/// 只解析字段与批次大小。跨文件约束由 [check] 统一检查。
pub fn parse(text: &str) -> Result<CatalogFile, CatalogError> {
    let file: CatalogFile =
        serde_json::from_str(text).map_err(|e| CatalogError::Parse(e.to_string()))?;
    if file.entries.len() > MAX_BATCH {
        return Err(CatalogError::TooMany {
            catalog: file.catalog,
            batch: file.batch,
            n: file.entries.len(),
        });
    }
    Ok(file)
}

/// 按批次顺序读入指定类的 NN 号数据，检查文件名与内容一致。
pub fn load_dir(dir: &Path, catalog: &str) -> Result<Vec<CatalogFile>, CatalogError> {
    let prefix = format!("{catalog}-");
    let io_error = |e: std::io::Error| CatalogError::Parse(format!("{}: {e}", dir.display()));
    let mut batches = BTreeMap::new();
    for item in fs::read_dir(dir).map_err(io_error)? {
        let item = item.map_err(io_error)?;
        let name = item.file_name();
        let Some(number) = name
            .to_str()
            .and_then(|s| s.strip_prefix(&prefix))
            .and_then(|s| s.strip_suffix(".json"))
        else {
            continue;
        };
        if number.len() != 2 || !number.bytes().all(|b| b.is_ascii_digit()) {
            return Err(CatalogError::Parse(format!("批号应为两位数字 {name:?}")));
        }
        batches.insert(number.parse::<u32>().unwrap(), item.path());
    }
    let mut out = Vec::new();
    for (batch, path) in batches {
        let file = parse(&fs::read_to_string(&path).map_err(io_error)?)?;
        if file.catalog != catalog || file.batch != batch || batch == 0 {
            return Err(CatalogError::Parse(format!(
                "{} 与类名或批号不符",
                path.display()
            )));
        }
        out.push(file);
    }
    Ok(out)
}

/// 清单里一行表格的最小描述，用于独立核对数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub file: String,
    pub section: String,
    pub listed_as: String,
    pub tier: String,
}
