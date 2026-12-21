//! 带状态变体的绑定方块（如朝向）：同一族换变体不拆站点，变体序号随放置传给站点。

use crate::site_host::{SiteBinding, SiteHost};
use mw_world::BlockId;

impl SiteHost {
    /// 与 `block` 同一状态族里序号为 `index` 的变体；`block` 没有状态时为 `None`。
    pub fn variant_of(&self, block: BlockId, index: u8) -> Option<BlockId> {
        self.families
            .iter()
            .find(|f| f.contains(&block))?
            .get(usize::from(index))
            .copied()
    }

    pub(crate) fn same_family(&self, a: BlockId, b: BlockId) -> bool {
        self.families
            .iter()
            .any(|f| f.contains(&a) && f.contains(&b))
    }

    /// 放下 `block` 时的命令参数：有状态族的方块带变体序号，其余用绑定里写的。
    pub(crate) fn place_args(&self, block: BlockId, binding: &SiteBinding) -> String {
        self.families
            .iter()
            .find_map(|f| f.iter().position(|&v| v == block))
            .map_or_else(|| binding.place_args.to_owned(), |i| i.to_string())
    }
}
