//! 包裹、打包机、拆包机与自动合成箱。

use crate::magic_essence_research_2::Unlocks;
use std::collections::BTreeMap;

/// 一个包裹至多装的物品种类数。
pub const PARCEL_KINDS: usize = 8;
/// 包裹里每种物品至多的件数。
pub const PARCEL_PER_KIND: u32 = 64;
/// 包裹物品的标识。
pub const PARCEL_ID: &str = "base:parcel";

/// 打包失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    /// 种类超过 8。
    TooManyKinds,
    /// 某种物品超过 64 件。
    TooMany(String),
    /// 包裹不可嵌套。
    Nested,
    /// 清单为空。
    Empty,
}

/// 包裹：记录内容清单的数据物品，不可堆叠，不可嵌套，在管道里只占 1 格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parcel {
    items: BTreeMap<String, u32>,
}

impl Parcel {
    /// 打包机：把设定的一批物品打成一个包裹。同种物品的件数会合并后再核对上限。
    pub fn pack(list: &[(&str, u32)]) -> Result<Parcel, PackError> {
        let mut items: BTreeMap<String, u32> = BTreeMap::new();
        for &(id, n) in list.iter().filter(|(_, n)| *n > 0) {
            if id == PARCEL_ID {
                return Err(PackError::Nested);
            }
            *items.entry(id.to_owned()).or_insert(0) += n;
        }
        if items.is_empty() {
            return Err(PackError::Empty);
        }
        if items.len() > PARCEL_KINDS {
            return Err(PackError::TooManyKinds);
        }
        if let Some((id, _)) = items.iter().find(|(_, &n)| n > PARCEL_PER_KIND) {
            return Err(PackError::TooMany(id.clone()));
        }
        Ok(Parcel { items })
    }

    /// 包裹的内容清单。
    pub fn items(&self) -> &BTreeMap<String, u32> {
        &self.items
    }

    /// 拆包机：按输出口各物品的空位还原清单；任何一种放不下就整个暂停、包裹原样保留（返回 `None`）。
    pub fn unpack(&self, room: &BTreeMap<String, u32>) -> Option<Vec<(String, u32)>> {
        let fits = self
            .items
            .iter()
            .all(|(id, &n)| room.get(id).copied().unwrap_or(0) >= n);
        fits.then(|| self.items.iter().map(|(k, &n)| (k.clone(), n)).collect())
    }
}

/// 一条 3×3 有序配方。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shaped {
    /// 产物标识。
    pub output: String,
    /// 九格摆放，按行排列。
    pub grid: [Option<String>; 9],
    /// 需要已解锁的研究项，没有则不限。
    pub research: Option<String>,
    /// 是否谐质配方（自动合成箱不做）。
    pub essence: bool,
}

/// 自动合成箱：输入格与某条已解锁的非谐质有序配方完全一致就合成，返回产物。
pub fn auto_craft<'a>(
    grid: &[Option<&str>; 9],
    recipes: &'a [Shaped],
    unlocks: &Unlocks,
) -> Option<&'a str> {
    recipes
        .iter()
        .filter(|r| !r.essence && r.research.as_deref().is_none_or(|x| unlocks.has(x)))
        .find(|r| r.grid.iter().zip(grid).all(|(a, b)| a.as_deref() == *b))
        .map(|r| r.output.as_str())
}
