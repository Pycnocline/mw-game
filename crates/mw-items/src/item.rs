//! 物品标识、堆叠与注册表。

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

use serde::Deserialize;

/// 数据错误。只带可读说明，调用方决定是否中止加载。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataError(pub String);

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DataError {}

impl From<serde_json::Error> for DataError {
    fn from(e: serde_json::Error) -> Self {
        DataError(format!("数据格式错误：{e}"))
    }
}

/// 运行期物品编号，只在同一份注册表内有效。存档和网络只使用字符串标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub u32);

/// 排序与界面分组用的类别，声明顺序即排序顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// 工具。
    Tool,
    /// 设备。
    Device,
    /// 方块。
    Block,
    /// 材料。
    Material,
    /// 其他。
    Other,
}

fn default_stack() -> u32 {
    64
}

impl Category {
    /// 小写英文名，与内容表里的写法一致。筛选规则按它比较类别。
    pub fn id(self) -> &'static str {
        match self {
            Category::Tool => "tool",
            Category::Device => "device",
            Category::Block => "block",
            Category::Material => "material",
            Category::Other => "other",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
/// 由内容包提供的单个物品声明，标识在同一张表内唯一。
pub struct ItemDef {
    /// 物品标识，全表唯一；存档与网络只用它。
    pub key: String,
    /// 界面显示的名称。
    pub name: String,
    /// 类别，用于排序与分组。
    pub category: Category,
    #[serde(default = "default_stack")]
    /// 基础堆叠上限，1 至 999，工具必须为 1；实际上限见 ItemRegistry::max_stack。
    pub max_stack: u32,
    /// 界面图标的主色，0xRRGGBB。渲染器没有贴图时用它画色块。
    #[serde(default)]
    pub color: u32,
    /// 材质包 `textures/item/` 下的贴图名，缺省取物品标识。
    #[serde(default)]
    pub icon: Option<String>,
    /// 扩容部件：背带、增容核或收纳包。
    #[serde(default)]
    pub expand: Option<crate::expand::Expand>,
    /// 可食用：右键长按吃掉一件。
    #[serde(default)]
    pub food: Option<crate::food::Food>,
    /// 挖掘工具属性：类别、等级、速度倍率与最大耐久度。
    #[serde(default)]
    pub tool: Option<crate::tool::ToolSpec>,
    /// 护甲属性：穿戴部位、护甲值、护甲韧性、击退抗性与最大耐久度。
    #[serde(default)]
    pub armor: Option<crate::armor::ArmorSpec>,
}

impl ItemDef {
    /// 贴图名：配置了 icon 用 icon，否则用标识。
    pub fn icon_name(&self) -> &str {
        self.icon.as_deref().unwrap_or(&self.key)
    }
}

#[derive(Deserialize)]
pub(crate) struct ItemFile {
    pub(crate) items: Vec<ItemDef>,
    #[serde(default)]
    pub(crate) insert_before: Vec<crate::catalog::Insertion>,
}

/// 一组同种物品。数量为 0 的堆不应存在。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemStack {
    /// 物品编号。
    pub item: ItemId,
    /// 件数，为 0 的堆不应存在。
    pub count: u32,
    /// 附加数据句柄。句柄不同的堆不合并，见 [`crate::data`]。
    pub data: Option<crate::data::DataId>,
}

impl ItemStack {
    /// 创建一堆没有附加数据的物品。
    pub fn new(item: ItemId, count: u32) -> Self {
        Self {
            item,
            count,
            data: None,
        }
    }

    /// 同种、同数据，数量改为 n。
    pub fn with_count(self, count: u32) -> Self {
        Self { count, ..self }
    }

    /// 两堆能否合并：物品和附加数据都相同。
    pub fn same_kind(&self, other: &ItemStack) -> bool {
        self.item == other.item && self.data == other.data
    }
}

#[derive(Debug, Default)]
/// 物品表的索引：按编号与标识查询，并保存增容堆叠倍数。
pub struct ItemRegistry {
    defs: Vec<ItemDef>,
    by_key: HashMap<String, ItemId>,
    /// 增容核带来的堆叠倍数，0 视为 1。只放大本来可叠放的物品。
    factor: AtomicU32,
    data: crate::data::SharedTable,
}

impl ItemRegistry {
    /// 同一张物品表的另一份：编号、定义和别名都一样，堆叠倍数与附加数据从头开始，互不相通。
    pub fn fresh(&self) -> Self {
        Self {
            defs: self.defs.clone(),
            by_key: self.by_key.clone(),
            ..Self::default()
        }
    }

    pub(crate) fn data_table(&self) -> &crate::data::SharedTable {
        &self.data
    }

    /// 从独立物品表构建。涉及多表顺序时使用 [`crate::Catalog`]。
    pub fn from_json(text: &str) -> Result<Self, DataError> {
        let file: ItemFile = serde_json::from_str(text)?;
        if !file.insert_before.is_empty() {
            return Err(DataError("分段物品表须通过 Catalog 组装".into()));
        }
        Self::from_defs(file.items)
    }

    pub(crate) fn from_defs(defs: Vec<ItemDef>) -> Result<Self, DataError> {
        let mut reg = Self::default();
        for def in defs {
            if def.max_stack == 0 || def.max_stack > 999 {
                return Err(DataError(format!(
                    "物品 {} 的堆叠上限须在 1 至 999 之间",
                    def.key
                )));
            }
            if let Some(spec) = def.tool {
                if def.max_stack != 1 {
                    return Err(DataError(format!("工具 {} 的堆叠上限必须为 1", def.key)));
                }
                if spec.speed_pct < 100 {
                    return Err(DataError(format!(
                        "工具 {} 的挖掘速度倍率不能低于 100",
                        def.key
                    )));
                }
            }
            if let Some(spec) = def.armor {
                if def.max_stack != 1 {
                    return Err(DataError(format!("护甲 {} 的堆叠上限必须为 1", def.key)));
                }
                if spec.max_durability == 0 {
                    return Err(DataError(format!(
                        "护甲 {} 的最大耐久度必须大于 0",
                        def.key
                    )));
                }
                if spec.knockback_resistance_permille > 1_000 {
                    return Err(DataError(format!(
                        "护甲 {} 的击退抗性不能超过 1000‰",
                        def.key
                    )));
                }
            }
            let id = ItemId(reg.defs.len() as u32);
            if reg.by_key.insert(def.key.clone(), id).is_some() {
                return Err(DataError(format!("物品标识重复：{}", def.key)));
            }
            reg.defs.push(def);
        }
        Ok(reg)
    }

    /// 让 `alias` 解析为 `target` 的编号。别名与已有键重复或目标不存在时报错。
    pub(crate) fn add_alias(&mut self, alias: &str, target: &str) -> Result<(), DataError> {
        let id = self
            .id(target)
            .ok_or_else(|| DataError(format!("别名 {alias} 的目标 {target} 不存在")))?;
        if self.by_key.insert(alias.to_owned(), id).is_some() {
            return Err(DataError(format!("别名 {alias} 与已有物品键重复")));
        }
        Ok(())
    }

    /// 按编号取物品定义；编号须来自本表，否则越界 panic。
    pub fn get(&self, id: ItemId) -> &ItemDef {
        &self.defs[id.0 as usize]
    }

    /// 按标识查编号，未知标识为 None。
    pub fn id(&self, key: &str) -> Option<ItemId> {
        self.by_key.get(key).copied()
    }

    /// 物品种类数。
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    /// 表中是否没有任何物品。
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    /// 按编号顺序遍历全部物品编号。
    pub fn ids(&self) -> impl Iterator<Item = ItemId> {
        (0..self.defs.len() as u32).map(ItemId)
    }

    /// 实际堆叠上限：基础上限乘增容倍数；工具恒为 1。
    pub fn max_stack(&self, id: ItemId) -> u32 {
        let base = self.get(id).max_stack;
        if base == 1 {
            return 1;
        }
        base * self.factor.load(Ordering::Relaxed).max(1)
    }

    /// 当前增容堆叠倍数，至少为 1。
    pub fn stack_factor(&self) -> u32 {
        self.factor.load(Ordering::Relaxed).max(1)
    }

    /// 单人游戏里只有一位玩家，倍数跟随玩家装的增容核。
    pub fn set_stack_factor(&self, factor: u32) {
        self.factor.store(factor.max(1), Ordering::Relaxed);
    }
}
