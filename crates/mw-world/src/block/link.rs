//! 登记之后设置方块的连接组。

use super::{BlockId, Registry};

impl Registry {
    /// 设置已登记方块接受哪些连接组的臂。带臂的方块在登记之后才知道自己连哪些组。
    pub fn set_link_groups(&mut self, id: BlockId, groups: u32) -> Result<(), String> {
        let def = self
            .defs
            .get_mut(id.0 as usize)
            .ok_or_else(|| format!("没有编号为 {} 的方块", id.0))?;
        def.link_groups = groups;
        Ok(())
    }
}
