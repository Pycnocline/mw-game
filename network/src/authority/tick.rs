//! 权威世界的一拍：各玩法按固定先后推进，再发布变化。

use super::dim_route::tick_extra;
use super::state::{refresh_publications, AuthorityState};
use anyhow::Result;

pub(super) fn tick(st: &mut AuthorityState) -> Result<()> {
    st.expire_players();
    st.tick_load_tickets();
    st.step_world()
        .and_then(|_| st.step_forces())
        .map(|_| st.reconcile_residency())
        .and_then(|_| st.step_wildlife())
        .and_then(|_| st.step_nature())
        .and_then(|_| st.step_fleet())
        .and_then(|_| st.step_hamlets())
        .and_then(|_| st.step_circuit())
        .and_then(|_| st.tick_life())
        .and_then(|_| st.step_campfires())
        .and_then(|_| st.step_farm())
        .and_then(|_| st.step_husbandry())
        .and_then(|_| st.step_combat())
        .and_then(|_| st.step_factory())
        .and_then(|_| st.step_hoppers())
        .and_then(|_| st.step_freight())
        .and_then(|_| st.step_web())
        .and_then(|_| st.beat_journal())
        .and_then(|_| refresh_publications(st).map(|_| ()))
        .and_then(|()| tick_extra(st))
}
