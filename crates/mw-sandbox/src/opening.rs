//! 开局的宽松程度：头几晚的远程怪、没床怎么过夜、出生点附近保证有什么矿。
//!
//! 要调开局手感只改这一个文件。规则各在自己的包里，单机和服务端的宿主把这里的数传进去。

use crate::campfire::{CAMPFIRE, FLAMES};
use mw_world::environment::DEFAULT_DAY_MS;

/// 开局的安稳期，按世界的游戏时间算（睡觉跳过的夜晚不计入）。
pub const CALM_MS: u64 = 3 * DEFAULT_DAY_MS;

/// 安稳期里刷怪出远程怪的百分比；过后回到平常的比例。
pub const CALM_ARCHER_PERCENT: u32 = 5;

/// 死后复活的这段时间里敌怪不盯上玩家（毫秒）；玩家先出手就提前结束。
pub const REVIVE_SHELTER_MS: u64 = 60_000;

/// 复活时，离复活点这么多格以内的敌怪直接消失，免得守着复活点一遍遍打死人。0 表示不清。
pub const REVIVE_CLEAR_BLOCKS: f32 = 32.0;

/// 出生点附近要有露头的矿：方块名和水平距离（格）。个别种子凑不齐时从前往后放宽，要紧的放后面。
pub const NEAR_ORES: [(&str, i64); 2] = [("base:ore_copper", 192), ("base:ore_tin", 192)];

/// 出生点旁边另补的浅矿：方块名和离出生点的距离（格）。第一条产线要铜约 4 锭、铁约 30 锭。
pub const STARTER_ORES: [(&str, i64); 2] = [("base:ore_copper", 40), ("base:ore_iron", 60)];

/// 没有床时能不能靠着篝火睡到天亮。
pub const REST_BY_CAMPFIRE: bool = true;

/// 能靠着过夜、但不绑定重生点的方块：点着的篝火，变了色的也算。
pub fn rest_spots() -> impl Iterator<Item = &'static str> {
    std::iter::once(CAMPFIRE)
        .chain(FLAMES.iter().map(|f| f.fire))
        .filter(|_| REST_BY_CAMPFIRE)
}
