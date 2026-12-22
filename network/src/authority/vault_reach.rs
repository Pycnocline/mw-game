//! 库网操作够不够得着：站在跟前，或拿着随身终端站在无线接入点的覆盖内。

use super::state::AuthorityState;
use mw_mod_player::Mode;
use mw_session::PlayerId;
use mw_vault_host::{in_reach_of_point, POCKET_ITEM};
use mw_world::BlockPos;

pub(super) fn reaches(st: &AuthorityState, player: PlayerId, pos: [i32; 3]) -> bool {
    super::factory_query::in_reach(st, player, pos) || through_pocket(st, player, pos)
}

/// 够得着但不是站在跟前：靠的是随身终端。
pub(super) fn only_by_pocket(st: &AuthorityState, player: PlayerId, pos: [i32; 3]) -> bool {
    !super::factory_query::in_reach(st, player, pos) && through_pocket(st, player, pos)
}

/// 站在终端跟前查看时，带着随身终端就绑定这张网并充满。
pub(super) fn dock(st: &mut AuthorityState, player: PlayerId, pos: [i32; 3]) {
    if !super::factory_query::in_reach(st, player, pos) || !carried(st, player) {
        return;
    }
    if let Some(f) = st.factory.as_mut() {
        f.vault_dock(player.0, pos);
    }
}

fn carried(st: &AuthorityState, player: PlayerId) -> bool {
    let Some(core) = st.players.core(player) else {
        return false;
    };
    st.players.registry().id(POCKET_ITEM).is_some_and(|id| {
        let modes = [Mode::Survival, Mode::Creative];
        modes.iter().any(|&m| core.inv(m).inv.count(id) > 0)
    })
}

fn through_pocket(st: &AuthorityState, player: PlayerId, pos: [i32; 3]) -> bool {
    let point = st
        .factory
        .as_ref()
        .is_some_and(|f| f.vault_is_point(pos) && f.vault_accepts(player.0, pos));
    let carried = carried(st, player);
    let feet = super::factory_query::feet_of(st, player);
    point
        && carried
        && feet.is_some_and(|f| {
            let [x, y, z] = f.map(|v| v.floor() as i32);
            in_reach_of_point(
                BlockPos::new(pos[0], pos[1], pos[2]),
                BlockPos::new(x, y, z),
            )
        })
}
