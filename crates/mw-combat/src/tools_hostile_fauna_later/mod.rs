//! 后期敌对生物与野外动物：瞬移幼体、震荡者、中立动物、工作犬提示、掉落表。
//!
//! 纯整数逻辑，随机量由调用方给种子与游戏刻；不破坏方块，不读取墙钟。
//! 没有给出的数值（瞬移距离、震荡半径与位移、掉落数量）一律作为参数传入。

mod effects;
mod hound_ext;
mod loot;

pub use effects::*;
pub use hound_ext::*;
pub use loot::*;

/// 工作犬吠叫的探测半径（格）。
pub const HOUND_BARK_RADIUS: u32 = 8;
/// 工作犬驯服所需的连续喂油脂次数。
pub const HOUND_TAME_FEEDS: u8 = 3;
/// 工作犬倒下后恢复所需的毫秒数。
pub const HOUND_DOWN_MS: u64 = 60_000;
/// 工作犬开始出现的最低阶段（G4 后期，阶段编号从 1 起）。
pub const HOUND_MIN_STAGE: u8 = 4;
/// 震荡者自爆是否破坏方块。
pub const SHOCK_BREAKS_BLOCKS: bool = false;
/// 瞬移幼体攻击是否造成伤害（只推开）。
pub const BLINKER_HIT_DAMAGE: u32 = 0;
/// 奖励袋的唯一来源，敌对生物掉落表不含奖励袋。
pub const REWARD_BAG_SOURCES: [&str; 2] = ["elite", "vault"];

pub(crate) const HIDE: &str = "base:hide";
pub(crate) const BONE: &str = "base:bone";
pub(crate) const FAT: &str = "base:fat";
pub(crate) const WOOL: &str = "base:wool";
pub(crate) const CHITIN: &str = "base:chitin";
pub(crate) const MEMBRANE: &str = "base:membrane";
/// 掉落表里来源不在本组的条目，非战斗来源由其所属内容组登记。
pub(crate) const EXTERNAL_ITEMS: [&str; 1] = [HIDE];

/// 生物对玩家的态度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    /// 中立：受袭才反击。
    Neutral,
    /// 敌对：主动攻击。
    Hostile,
    /// 可驯服：驯服后跟随玩家。
    Tameable,
}

/// 按条目 id 查询态度，未登记返回 `None`。
pub fn temper(id: &str) -> Option<Temper> {
    Some(match id {
        "base:mob_blinker" | "base:fauna_boar" | "base:fauna_sheep" | "base:fauna_hare" => {
            Temper::Neutral
        }
        "base:fauna_work_hound" => Temper::Tameable,
        "base:mob_shocker" | "base:mob_slinger" | "base:mob_crawler" | "base:mob_lurker"
        | "base:mob_burrower" | "base:mob_glider" => Temper::Hostile,
        _ => return None,
    })
}

/// 中立生物是否进入攻击状态：只在被攻击之后。
pub fn neutral_aggro(was_attacked: bool) -> bool {
    was_attacked
}
