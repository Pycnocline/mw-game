//! 单机宿主执行生物域操作的一条龙：核对、叠加、提交，返回这次产生的生命周期事件。

use mw_mod_actors::{
    commit, ActorEvent, ActorsDomain, ActorsRead, ActorsStage, ActorsState, Intent, Op,
};
use mw_runtime::{ActorDelta, Domain, Reject};

/// 在生物域状态上执行一个操作。提交后立刻取走入队事件：单机没有“下一刻发出”的订阅方，
/// 事件只经返回值交给调用方。被拒绝时状态不变。
pub(crate) fn run(state: &mut ActorsState, op: Op) -> Result<Vec<ActorEvent>, Reject> {
    let checked = ActorsDomain::check(&*state, &Intent::new(op))?;
    let mut stage = ActorsStage::default();
    ActorsDomain::apply(&*state, &mut stage, &checked.plan)?;
    let events = stage.events().to_vec();
    commit(state, stage);
    state.take_events();
    Ok(events)
}

/// 收集活跃个体所在的区块；给定 `sim` 时仅保留落在有效模拟范围内的区块。
pub(crate) fn collect_regions(
    state: &ActorsState,
    sim: Option<&mw_world::sim_range::SimRange>,
) -> Vec<mw_runtime::ChunkPos> {
    let mut regions: Vec<mw_runtime::ChunkPos> = state
        .book()
        .active()
        .map(|r| r.pose.chunk())
        .filter(|c| sim.is_none_or(|range| range.contains(mw_world::ChunkPos::new(c.x, c.y, c.z))))
        .collect();
    regions.sort_unstable();
    regions.dedup();
    regions
}

/// 把事件还原成增量。生成与移动的记录取提交后的台账，同批里先生成再移动的个体两条都带终点位姿。
pub(crate) fn deltas(state: &ActorsState, events: &[ActorEvent]) -> Vec<ActorDelta> {
    events
        .iter()
        .filter_map(|e| match *e {
            ActorEvent::Spawned { id, .. } => state.book().get(id).map(|r| ActorDelta::Spawned(*r)),
            ActorEvent::Moved { id, .. } => state
                .book()
                .get(id)
                .map(|r| ActorDelta::Moved { id, pose: r.pose }),
            ActorEvent::Removed { id } => Some(ActorDelta::Removed { id }),
        })
        .collect()
}
