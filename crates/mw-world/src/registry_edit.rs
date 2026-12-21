//! 登记之后就地补充方块定义：宿主在各玩法包登记完占位方块后，改它们的交互与遮挡标志。

use crate::block::{BlockDef, BlockId, Registry};

impl Registry {
    /// 就地修改已登记方块的定义。名称与编号不变，改名会被拒绝（名称表不随之更新）。
    pub fn update(&mut self, id: BlockId, edit: impl FnOnce(&mut BlockDef)) -> Result<(), String> {
        let def = self
            .defs
            .get_mut(id.0 as usize)
            .ok_or_else(|| format!("没有编号为 {} 的方块", id.0))?;
        let name = def.name.clone();
        edit(def);
        if def.name != name {
            def.name = name.clone();
            return Err(format!("不允许改方块名：{name}"));
        }
        Ok(())
    }
}
