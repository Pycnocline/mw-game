//! 定制机和软件的目录。模组以声明式数据表向这里登记，不跑代码。

use std::collections::BTreeMap;
use std::fmt;

use crate::Effect;

/// 成品设备：给出固定的数字。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appliance {
    /// 带命名空间的标识，例如 `base:index_unit`。
    pub id: String,
    /// 耗电。
    pub power: u32,
    /// 给出的数字。
    pub effects: Vec<(Effect, u32)>,
}

/// 软件的一行数值看哪个配件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// 处理器。
    Cpu,
    /// 内存。
    Memory,
}

/// 软件的一行：看哪个配件、给哪个数字、三档各多少。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// 给出的数字。
    pub effect: Effect,
    /// 看哪个配件。
    pub source: Source,
    /// 一至三档的值。
    pub values: [u32; 3],
}

/// 一款服务器软件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Software {
    /// 带命名空间的标识，例如 `base:order_scheduler`。
    pub id: String,
    /// 数值表。
    pub rows: Vec<Row>,
}

/// 登记被拒的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// 标识为空或缺少命名空间。
    BadId(String),
    /// 标识已经登记过。
    Duplicate(String),
    /// 同一件设备或软件把一个数字写了两次。
    RepeatedEffect(String),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadId(id) => write!(f, "机柜设备标识不合法：{id:?}"),
            Self::Duplicate(id) => write!(f, "机柜设备标识重复：{id}"),
            Self::RepeatedEffect(id) => write!(f, "{id} 重复给出同一个数字"),
        }
    }
}

impl std::error::Error for CatalogError {}

/// 全部定制机和软件。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    appliances: BTreeMap<String, Appliance>,
    software: BTreeMap<String, Software>,
}

fn check_id(id: &str, taken: bool, effects: &[Effect]) -> Result<(), CatalogError> {
    match id.split_once(':') {
        Some((space, name)) if !space.is_empty() && !name.is_empty() => {}
        _ => return Err(CatalogError::BadId(id.into())),
    }
    if taken {
        return Err(CatalogError::Duplicate(id.into()));
    }
    let repeated = effects
        .iter()
        .enumerate()
        .any(|(i, e)| effects[..i].contains(e));
    if repeated {
        return Err(CatalogError::RepeatedEffect(id.into()));
    }
    Ok(())
}

impl Catalog {
    /// 空目录。游戏自带的内容用 [`Catalog::builtin`]。
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记一种定制机。定制机和软件各用各的标识空间。
    pub fn add_appliance(&mut self, a: Appliance) -> Result<(), CatalogError> {
        let effects: Vec<Effect> = a.effects.iter().map(|e| e.0).collect();
        check_id(&a.id, self.appliances.contains_key(&a.id), &effects)?;
        self.appliances.insert(a.id.clone(), a);
        Ok(())
    }

    /// 登记一款软件。
    pub fn add_software(&mut self, s: Software) -> Result<(), CatalogError> {
        let effects: Vec<Effect> = s.rows.iter().map(|r| r.effect).collect();
        check_id(&s.id, self.software.contains_key(&s.id), &effects)?;
        self.software.insert(s.id.clone(), s);
        Ok(())
    }

    /// 按标识查定制机。
    pub fn appliance(&self, id: &str) -> Option<&Appliance> {
        self.appliances.get(id)
    }

    /// 按标识查软件。
    pub fn software(&self, id: &str) -> Option<&Software> {
        self.software.get(id)
    }

    /// 全部定制机，按标识排序。
    pub fn appliances(&self) -> impl Iterator<Item = &Appliance> {
        self.appliances.values()
    }

    /// 全部软件，按标识排序。
    pub fn all_software(&self) -> impl Iterator<Item = &Software> {
        self.software.values()
    }
}
