//! 库网操作够不够得着：站在跟前，或拿着随身终端站在无线接入点的覆盖内。

use super::state::AuthorityState;
use mw_mod_player::Mode;
use mw_session::PlayerId;
use mw_vault_host::{in_reach_of_point, POCKET_ITEM};
use mw_world::BlockPos;

pub(super) fn reaches(st: &AuthorityState, player: PlayerId, pos: [i32; 3]) -> bool {
    super::factory_query::in_reach(st, player, pos) || through_pocket(st, player, pos)
}

fn through_pocket(st: &AuthorityState, player: PlayerId, pos: [i32; 3]) -> bool {
    let point = st.factory.as_ref().is_some_and(|f| f.vault_is_point(pos));
    let Some(core) = st.players.core(player) else {
        return false;
    };
    let carried = st.players.registry().id(POCKET_ITEM).is_some_and(|id| {
        let modes = [Mode::Survival, Mode::Creative];
        modes.iter().any(|&m| core.inv(m).inv.count(id) > 0)
    });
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
