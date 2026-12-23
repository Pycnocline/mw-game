//! 服务端给信号传感器报现状：时间、当前维度里玩家与敌怪的位置。规则在 `mw-circuit`。

use crate::authority::state::AuthorityState;
use mw_circuit::{Cell, Senses};

impl AuthorityState {
    pub(in crate::authority) fn circuit_senses(&self, players: &[Cell]) -> Senses {
        Senses {
            night: self.wildlife.is_night(),
            moon: (self.wildlife.environment().day_index() % 8) as u8,
            players: players.to_vec(),
            mobs: self.hostile_cells(),
        }
    }

    #[cfg(feature = "combat")]
    fn hostile_cells(&self) -> Vec<Cell> {
        use mw_mod_combat::host::{MOB_ARCHER_KIND, MOB_SHOCKER_KIND, MOB_WANDERER_KIND};
        let hostile = [MOB_WANDERER_KIND, MOB_ARCHER_KIND, MOB_SHOCKER_KIND];
        let mobs = self.wildlife.active_of_any(&hostile);
        mobs.iter()
            .map(|(_, pose)| pose.pos_mm.map(|v| v.div_euclid(1000)))
            .collect()
    }

    #[cfg(not(feature = "combat"))]
    fn hostile_cells(&self) -> Vec<Cell> {
        Vec::new()
    }
}
