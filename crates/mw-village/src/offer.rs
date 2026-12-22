//! 货单：数据文件里的交易条目与解锁条件。

use crate::Profession;
use serde::Deserialize;
use std::collections::BTreeSet;

/// 内置货单。
pub const OFFERS_JSON: &str = include_str!("../data/offers.json");

/// 交易方向，以玩家为主语。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// 玩家把货卖给村民，得工分。
    Sell,
    /// 玩家花工分向村民买货。
    Buy,
}

/// 条目何时开放。时代从 0（石器）起数。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Gate {
    /// 玩家到了这个时代起开放。
    From(u8),
    /// 属于该时代的材料：玩家走到更晚的时代才能买，免得用工分跳过时代门槛。
    Material(u8),
}

impl Gate {
    /// 玩家当前时代为 `era` 时是否开放。
    pub fn open(self, era: u8) -> bool {
        match self {
            Self::From(first) => era >= first,
            Self::Material(of) => era > of,
        }
    }
}

/// 一条交易。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    /// 货单内唯一的名字。
    pub id: String,
    /// 由哪个行当经手。
    pub profession: Profession,
    /// 方向。
    pub side: Side,
    /// 不带命名空间的物品名。
    pub item: String,
    /// 一手的件数。
    pub count: u32,
    /// 一手的工分价。
    pub price: u32,
    /// 每个游戏日最多成交的手数。
    pub daily_limit: u32,
    /// 开放条件。
    pub gate: Gate,
}

/// 货单数据有误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// JSON 不合格式。
    Json(String),
    /// 名字重复。
    Duplicate(String),
    /// 件数、价格或限量为零。
    Zero(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    offers: Vec<Offer>,
}

/// 校验过的货单。
#[derive(Clone, Debug)]
pub struct OfferBook {
    offers: Vec<Offer>,
}

impl OfferBook {
    /// 读入并校验货单。
    pub fn from_json(json: &str) -> Result<Self, CatalogError> {
        let file: File =
            serde_json::from_str(json).map_err(|e| CatalogError::Json(e.to_string()))?;
        let mut seen = BTreeSet::new();
        for offer in &file.offers {
            if !seen.insert(offer.id.as_str()) {
                return Err(CatalogError::Duplicate(offer.id.clone()));
            }
            if offer.count == 0 || offer.price == 0 || offer.daily_limit == 0 {
                return Err(CatalogError::Zero(offer.id.clone()));
            }
        }
        Ok(Self {
            offers: file.offers,
        })
    }

    /// 全部条目，按数据文件顺序。
    pub fn all(&self) -> &[Offer] {
        &self.offers
    }

    /// 按名字取条目。
    pub fn get(&self, id: &str) -> Option<&Offer> {
        self.offers.iter().find(|o| o.id == id)
    }

    /// 某行当在时代 `era` 开放的条目。
    pub fn open_for(&self, profession: Profession, era: u8) -> impl Iterator<Item = &Offer> {
        self.offers
            .iter()
            .filter(move |o| o.profession == profession && o.gate.open(era))
    }
}
