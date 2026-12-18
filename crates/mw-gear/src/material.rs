use std::collections::HashMap;

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialError(pub String);

impl std::fmt::Display for MaterialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MaterialError {}

/// 一种可做工具部件的材料。数值全为整数。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Material {
    pub key: String,
    pub name: String,
    /// 工艺档位 0 至 9。
    pub tier: u8,
    /// 硬度等级，能挖硬度等级不高于它的方块。
    pub hardness: u8,
    /// 每秒破坏量。
    pub efficiency: u32,
    /// 做刃部时的基础耐久。
    pub durability: u32,
    /// 做握柄时的耐久系数（百分比），`None` 表示不可做握柄。
    pub handle: Option<u32>,
    /// 做箍件时的固定耐久加值。
    pub binding: u32,
    /// 特性标识，效果由使用方按键名解释。
    #[serde(default)]
    pub traits: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    materials: Vec<Material>,
}

/// 材料表，按键名查找。
#[derive(Debug, Default, Clone)]
pub struct MaterialTable {
    list: Vec<Material>,
    by_key: HashMap<String, usize>,
}

impl MaterialTable {
    pub fn from_json(text: &str) -> Result<Self, MaterialError> {
        let file: File =
            serde_json::from_str(text).map_err(|e| MaterialError(format!("材料格式错误：{e}")))?;
        let mut t = Self::default();
        for m in file.materials {
            if m.efficiency == 0 || m.durability == 0 {
                return Err(MaterialError(format!(
                    "材料 {} 的效率和耐久必须大于 0",
                    m.key
                )));
            }
            if t.by_key.insert(m.key.clone(), t.list.len()).is_some() {
                return Err(MaterialError(format!("材料 {} 重复", m.key)));
            }
            t.list.push(m);
        }
        Ok(t)
    }

    pub fn get(&self, key: &str) -> Option<&Material> {
        self.by_key.get(key).map(|&i| &self.list[i])
    }

    pub fn iter(&self) -> impl Iterator<Item = &Material> {
        self.list.iter()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}
