//! 手持桶舀放水和熔岩的规则。单机和服务端共用这一份。
//!
//! 只做水和熔岩这两种世界里的流体（有源方块的）；气体桶和油桶装的是机器里的流体，不放进世界。

use mw_world::{BlockId, BlockRegistry};

/// 空桶的物品标识，写在 items.json。
pub const EMPTY_BUCKET: &str = "bucket";

/// 满桶物品标识与它装的流体源方块名。
pub const FILLED_BUCKETS: [(&str, &str); 2] =
    [("bucket_water", "base:water"), ("bucket_lava", "base:lava")];

/// 空桶舀起名叫 `block` 的流体源方块后得到的满桶；舀不起返回 `None`。
pub fn filled_bucket(block: &str) -> Option<&'static str> {
    FILLED_BUCKETS
        .iter()
        .find(|(_, b)| *b == block)
        .map(|(item, _)| *item)
}

/// 满桶 `item` 倒出来的流体源方块名；不是满桶返回 `None`。
pub fn poured_block(item: &str) -> Option<&'static str> {
    FILLED_BUCKETS
        .iter()
        .find(|(i, _)| *i == item)
        .map(|(_, block)| *block)
}

/// 现在是 `id` 的格子能不能倒进流体源：空气、不实心的非流体方块，或流动中的流体。
pub fn can_pour_into(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    mw_world::fluid::replaceable(reg, id) || reg.fluid(id).is_some_and(|f| !f.is_source())
}
