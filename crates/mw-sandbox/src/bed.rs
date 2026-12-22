//! 两格长的床：床尾与床头各占一格，可制作、可绑定重生点并跳过夜晚。
//!
//! 两半各是一个水平朝向状态族（`base:bed` 与 `base:bed_head`，变体名带 `:east` 等后缀）。
//! 朝向记的是床尾冲着哪一边：朝北（0）时床头在 +z。物品只对应床尾；床头不能单独放，
//! 拆任意一半整张床一起没，只掉一张。哪一格配哪一格只由本模块回答，别处不要自己算偏移。
//!
//! 独立于基础建筑与家具分组登记（放在库网方块与木门之后）。

use mw_world::body::turned;
use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Registry, StateKind, TextureLayout};

/// 床尾（物品放下的那一半）方块名，朝北。
pub const BED_BLOCK: &str = "base:bed";
/// 床头方块名，朝北。
pub const BED_HEAD_BLOCK: &str = "base:bed_head";

/// 变体名后缀，下标即朝向。
const FACINGS: [&str; 4] = ["", ":east", ":south", ":west"];
/// 没有资源包时挡人与点选的高度（1/32 格），和默认资源包的被面一样高。
pub const BED_HEIGHT: u8 = 18;

/// 一半床认得的另一半。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Half {
    /// 这一格是不是床头。
    pub head: bool,
    /// 另一半相对这一格的偏移。
    pub offset: [i32; 3],
    /// 另一半应该是哪个方块。
    pub other: String,
}

/// `name` 是床的哪一半。不是床返回 `None`。
pub fn half(name: &str) -> Option<Half> {
    let (head, suffix) = match name.strip_prefix(BED_HEAD_BLOCK) {
        Some(rest) => (true, rest),
        None => (false, name.strip_prefix(BED_BLOCK)?),
    };
    let turn = FACINGS.iter().position(|f| *f == suffix)? as u8;
    let toward_head = turned([0, 0, 1], turn);
    let (offset, base) = match head {
        true => (toward_head.map(|v| -v), BED_BLOCK),
        false => (toward_head, BED_HEAD_BLOCK),
    };
    Some(Half {
        head,
        offset,
        other: format!("{base}{suffix}"),
    })
}

/// 是不是床（任意一半、任意朝向）。
pub fn is_bed(name: &str) -> bool {
    half(name).is_some()
}

/// 全部八个床方块名。
pub fn names() -> impl Iterator<Item = String> {
    [BED_BLOCK, BED_HEAD_BLOCK]
        .into_iter()
        .flat_map(|base| FACINGS.iter().map(move |f| format!("{base}{f}")))
}

/// 在注册表末尾登记床的两个状态族，复用 `base:planks` 的纹理槽位（缺失时分配新槽）。
/// 返回朝北床尾的编号。
pub fn register_bed_block(reg: &mut Registry) -> Result<BlockId, String> {
    let textures = match reg.lookup("base:planks").and_then(|id| reg.def(id)) {
        Some(def) => def.textures,
        None => {
            let mut slots = reg.texture_slots();
            slots.solid(BED_BLOCK, TextureLayout::Cube)?.textures
        }
    };
    let shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, BED_HEIGHT, 32])]);
    let mut foot = None;
    for name in [BED_BLOCK, BED_HEAD_BLOCK] {
        let mut def = BlockDef::solid(name, textures[0]);
        def.textures = textures;
        def.opaque = false;
        def.usable = true;
        def.needs_support = true;
        def.break_ms = 600;
        def.shape = shape.clone();
        let first = reg.register_stateful(def, StateKind::Facing4)?;
        foot.get_or_insert(first);
    }
    foot.ok_or_else(|| "床没有登记上".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_point_at_each_other() {
        for name in names() {
            let a = half(&name).unwrap();
            let b = half(&a.other).unwrap();
            assert_eq!(b.other, name);
            assert_eq!(b.offset, a.offset.map(|v| -v));
            assert_ne!(a.head, b.head);
        }
        assert!(!is_bed("base:bedrock") && !is_bed("base:bed:up"));
    }

    #[test]
    fn registers_every_name() {
        let mut reg = Registry::new();
        register_bed_block(&mut reg).unwrap();
        assert!(names().all(|n| reg.lookup(&n).is_some()));
    }
}
