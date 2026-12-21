//! 后期护甲组的状态与只读视图。

use mw_gear::tools_modular_armor_later::{
    set_bonus_active, ArmorMod, ArmorPiece, ArmorSlot, Fastener, Fireproof, Lining, PlateMaterial,
};
use std::collections::BTreeMap;

pub(crate) const MODS: [ArmorMod; 4] = [
    ArmorMod::Step,
    ArmorMod::Fireproof,
    ArmorMod::Featherfall,
    ArmorMod::Breath,
];

/// 本组的全部运行状态。
#[derive(Default)]
pub(crate) struct ArmorLater {
    pub pieces: BTreeMap<u32, ArmorPiece>,
    /// 各部位当前穿着的护甲编号。
    pub worn: BTreeMap<ArmorSlot, u32>,
    pub fireproof: Fireproof,
}

impl ArmorLater {
    /// 穿着中且未损坏的护甲：损坏的护甲不再提供改装效果与整套加成。
    pub(crate) fn active(&self) -> Vec<ArmorPiece> {
        self.worn
            .values()
            .filter_map(|id| self.pieces.get(id))
            .filter(|p| !p.is_broken())
            .cloned()
            .collect()
    }
}

/// 按键名在枚举全集里找值。
pub(crate) fn pick<T: Copy>(all: &[T], key: impl Fn(T) -> &'static str, k: &str) -> Option<T> {
    all.iter().copied().find(|v| key(*v) == k)
}

pub(crate) fn mod_key(m: ArmorMod) -> &'static str {
    m.id().trim_start_matches("base:armor_mod_")
}

/// 单件护甲的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmorPieceView {
    /// 护甲编号。
    pub id: u32,
    /// 部位键名。
    pub slot: String,
    /// 甲片材料键名。
    pub plate: String,
    /// 衬里键名。
    pub lining: String,
    /// 扣件键名。
    pub fastener: String,
    /// 已装改装件键名，按安装顺序。
    pub mods: Vec<String>,
    /// 当前磨损。
    pub wear: u32,
    /// 耐久上限。
    pub durability: u32,
    /// 是否损坏。
    pub broken: bool,
}

/// 本组只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArmorLaterView {
    /// 全部护甲，按编号升序。
    pub pieces: Vec<ArmorPieceView>,
    /// 穿着中的护甲编号，按头、胸、腿、脚顺序。
    pub worn: Vec<u32>,
    /// 整套加成是否生效。
    pub set_bonus: bool,
    /// 防火改装件的冷却结束毫秒。
    pub fireproof_ready_at_ms: u64,
}

pub(crate) fn view(a: &ArmorLater) -> ArmorLaterView {
    let pieces = a
        .pieces
        .iter()
        .map(|(&id, p)| ArmorPieceView {
            id,
            slot: p.slot.key().into(),
            plate: p.plate.key().into(),
            lining: p.lining.key().into(),
            fastener: p.fastener.key().into(),
            mods: p.mods.iter().map(|m| mod_key(*m).into()).collect(),
            wear: p.wear,
            durability: p.max_durability(),
            broken: p.is_broken(),
        })
        .collect();
    let worn = ArmorSlot::ALL
        .iter()
        .filter_map(|s| a.worn.get(s).copied())
        .collect();
    ArmorLaterView {
        pieces,
        worn,
        set_bonus: set_bonus_active(&a.active()),
        fireproof_ready_at_ms: a.fireproof.ready_at_ms(),
    }
}

pub(crate) fn lookups() -> (
    [PlateMaterial; 4],
    [Lining; 3],
    [Fastener; 4],
    [ArmorSlot; 4],
) {
    (
        PlateMaterial::ALL,
        Lining::ALL,
        Fastener::ALL,
        ArmorSlot::ALL,
    )
}
