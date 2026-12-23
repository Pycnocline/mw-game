//! 一步推进里各钩子共用的现场：世界、玩家、背包和本步的请求与结果。

use crate::dropped::Dropped;
use crate::survival::{Bindings, Survival};
use mw_player::{Hit, Player, UseAction};
use mw_stream::ChunkStreamer;
use mw_world::{Registry, WorldEvent};

pub(crate) struct Frame<'a> {
    pub streamer: &'a mut ChunkStreamer,
    pub registry: &'a Registry,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub player: &'a Player,
    pub bindings: &'a Bindings,
    pub physics: &'a mut crate::physics_host::Physics,
    /// 启动时冻结的只读物理注册表（底座默认材质 + 玩法包声明）。
    pub phys_registry: &'a mw_physics::PhysicsRegistry,
    pub survival: Option<Survival<'a>>,
    pub events: &'a [WorldEvent],
    pub terrain_events: &'a [WorldEvent],
    pub dt: f32,
    pub eye: glam::Vec3,
    /// 当前帧的有效模拟距离范围；`None` 表示不限制（如停放维度追赶）。
    pub sim_range: Option<&'a mw_world::sim_range::SimRange>,
    /// 玩家在每个够得着的附着空间里的位置。
    pub decks: Vec<crate::spaces::DeckFeet>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub action: Option<UseAction>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub target: Option<Hit>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub pressed: bool,
    pub drops: Vec<Dropped>,
    #[cfg(feature = "factory")]
    pub vacuum_enabled: bool,
    #[cfg(feature = "factory")]
    pub vacuum_changed: bool,
    #[cfg(feature = "factory")]
    pub industry_pool: Option<&'a mw_runtime::SimPool>,
    pub times: &'a mut crate::step_times::StepTimes,
    /// 本步要执行的动作请求，到达序即队列序，由 `base:actions` 钩子消费。
    pub requests: Vec<crate::actions::Req>,
    /// 动作钩子的结果，与请求同序。
    pub results: Vec<crate::actions::ActionResult>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub notices: &'a mut Vec<String>,
    /// 玩家脚下附着空间的掉落位置与局部眼睛；不在上面或无人时为 `None`。
    pub rider: Option<(mw_mod_drops::DropLocation, glam::Vec3)>,
}
