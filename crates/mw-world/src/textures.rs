//! 按方块外观连续分配六个面的逻辑纹理槽。一个登记批次只扫描一次原有定义。

use crate::{BlockDef, BlockId, BlockRegistry, Registry};

/// 六面共用纹理的方式。正面朝 +z。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureLayout {
    /// 所有面使用同一槽。
    Cube,
    /// 侧面一槽，顶底面共用另一槽。
    Capped,
    /// 侧面、正面、顶底面各一槽。
    Faced,
}

/// 一批新定义使用的分配器，不持有图形资源。
pub struct TextureSlots(u32);

impl Registry {
    /// 从当前最高纹理编号之后起算。分批登记时，每批开始前重新取得分配器。
    pub fn texture_slots(&self) -> TextureSlots {
        let last = (0..self.len())
            .filter_map(|i| self.def(BlockId(i as u32)))
            .flat_map(|d| d.textures)
            .max()
            .unwrap_or(0);
        TextureSlots(last)
    }
}

impl TextureSlots {
    /// 分配纹理并返回尚未登记的实心方块定义。溢出时不占用任何槽。
    pub fn solid(&mut self, name: &str, layout: TextureLayout) -> Result<BlockDef, String> {
        let count = match layout {
            TextureLayout::Cube => 1,
            TextureLayout::Capped => 2,
            TextureLayout::Faced => 3,
        };
        let last = self.0.checked_add(count).ok_or("纹理槽已用尽")?;
        let side = self.0 + 1;
        let front = if layout == TextureLayout::Faced {
            side + 1
        } else {
            side
        };
        let mut def = BlockDef::solid(name, side);
        def.textures = [side, side, last, last, front, side];
        self.0 = last;
        Ok(def)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highest_face_wins_and_rejected_layout_does_not_consume_slots() {
        let mut registry = Registry::new();
        let mut first = BlockDef::solid("test:first", 1);
        first.textures[2] = u32::MAX - 2;
        registry.register(first).unwrap();
        let mut slots = registry.texture_slots();
        assert!(slots.solid("test:large", TextureLayout::Faced).is_err());
        let last = slots.solid("test:last", TextureLayout::Capped).unwrap();
        assert_eq!(last.textures[2], u32::MAX);
        assert!(slots.solid("test:more", TextureLayout::Cube).is_err());
    }
}
