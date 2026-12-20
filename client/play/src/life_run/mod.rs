//! 单机的生命与世界类操作：开门、睡觉、死亡遗物、进食、受伤与体征饮食推进，
//! 全部经 `mw_actions::life::run_life` 核对、`commit_life` 提交。
//!
//! 体征 `VitalsState`、饮食 `Diets` 是这些状态唯一的写者（见 [`LifeDomains`]），
//! 宿主不再直接改 `mw-vitals` 的 `Vitals` 或 `PlayerDiet`。与 `actions` 模块相同的做法：
//! 域视图要求 `'static`，借不到 `VoxelGame`，所以每次请求前取一份只含所需内容的快照
//! （地形窗口、本机玩家、遗物箱），提交后再写回单机原有的世界、箱子、背包与重生点。
//! 存档格式不变：体征仍是 `"生命 氧气毫秒"` 文本，饮食仍是 `PlayerDiet` 文本，
//! 随 `host-player` 记录同代保存。
//!
//! 与 `actions` 的区别：生命状态属于玩家而不属于某个维度，不能放进每维度一份的 `PlayState`，
//! 所以不挂在 `Stage::Commands` 钩子里，而是在 `VoxelGame` 的帧步里同步执行，
//! 仍是“核对、提交、同一步内完成”。细节与语义差异见
//! `docs/design/foundation/actions-contract.md` 第 7 节。

mod domains;
mod ops;
mod rig;
mod world_ops;

pub(crate) use domains::LifeDomains;
pub(crate) use rig::Rig;

#[cfg(test)]
mod tests;
