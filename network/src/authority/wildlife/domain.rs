//! 环境域与生物域的“核对、叠加、提交”一条龙。服务端与单机宿主走同一套域契约。

use mw_mod_actors::{
    commit as commit_actors, ActorEvent, ActorsDomain, ActorsRead, ActorsStage, ActorsState,
    Intent as ActorIntent, Op as ActorOp,
};
use mw_mod_environment::{
    commit as commit_env, EnvironmentDomain, EnvironmentStage, EnvironmentState,
    Intent as EnvIntent, Op as EnvOp,
};
use mw_runtime::{
    actors_save::{ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN},
    ActorDelta, Domain, Reject, StateStore,
};
use std::collections::BTreeMap;

/// 读本世界的三个旧生物域，缺的域交给解码当作没存过。
pub(super) fn read_actor_group(
    store: &mut dyn StateStore,
) -> anyhow::Result<BTreeMap<&'static str, Vec<u8>>> {
    let mut out = BTreeMap::new();
    for name in [ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN] {
        if let Some(bytes) = store.read_state(name)? {
            out.insert(name, bytes);
        }
    }
    Ok(out)
}

/// 在环境域上执行一个操作。被拒绝时状态不变。
pub(super) fn run_env(state: &mut EnvironmentState, op: EnvOp) -> Result<(), Reject> {
    let intent = EnvIntent {
        op,
        expect_rev: None,
    };
    let checked = EnvironmentDomain::check(&*state, &intent)?;
    let mut stage = EnvironmentStage::default();
    EnvironmentDomain::apply(&*state, &mut stage, &checked.plan)?;
    commit_env(state, &stage);
    Ok(())
}

/// 把环境域的拒绝原因转成给管理员看的文字。
pub(super) fn reject_text(why: Reject) -> String {
    match why {
        Reject::Invalid(text) => text.to_owned(),
        other => other.to_string(),
    }
}

/// 在生物域上执行一个操作，返回这次产生的生命周期事件。服务端没有“下一刻发出”的订阅方，
/// 提交后立刻取走入队事件，事件只经返回值交给发布流。被拒绝时状态不变。
pub(super) fn run_actors(state: &mut ActorsState, op: ActorOp) -> Result<Vec<ActorEvent>, Reject> {
    let checked = ActorsDomain::check(&*state, &ActorIntent::new(op))?;
    let mut stage = ActorsStage::default();
    ActorsDomain::apply(&*state, &mut stage, &checked.plan)?;
    let events = stage.events().to_vec();
    commit_actors(state, stage);
    state.take_events();
    Ok(events)
}

/// 把事件还原成发布流用的增量。生成与移动取提交后的台账，同批先生成再移动的个体两条都带终点位姿。
pub(super) fn deltas(state: &ActorsState, events: &[ActorEvent]) -> Vec<ActorDelta> {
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
