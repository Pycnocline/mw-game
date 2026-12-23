//! 单机给信号传感器报现状：时间、玩家与敌怪的位置。规则在 `mw-circuit`。

use crate::game::VoxelGame;
use mw_circuit::Senses;

impl VoxelGame {
    /// 只有天时的现状，停放的维度用。
    pub(crate) fn sky_senses(&self) -> Senses {
        let env = self.environment_view();
        Senses {
            night: env.is_night,
            moon: (env.day_index % 8) as u8,
            ..Senses::default()
        }
    }

    /// 当前维度的现状。
    pub(crate) fn circuit_senses(&self) -> Senses {
        Senses {
            players: vec![self.player.body.pos.to_array().map(|v| v.floor() as i32)],
            mobs: self.hostile_cells(),
            ..self.sky_senses()
        }
    }

    #[cfg(feature = "combat")]
    fn hostile_cells(&self) -> Vec<[i32; 3]> {
        use mw_mod_actors::ActorsRead;
        use mw_mod_combat::host::{MOB_BLINKER_KIND, MOB_KINDS};
        let actors = &self.dim.actors.domain;
        let hostile = |kind| {
            let name = actors.names().name(kind);
            name.is_some_and(|k| k != MOB_BLINKER_KIND && MOB_KINDS.contains(&k))
        };
        let active = actors.book().active().filter(|r| hostile(r.kind));
        active
            .map(|r| r.pose.pos_mm.map(|v| v.div_euclid(1000)))
            .collect()
    }

    #[cfg(not(feature = "combat"))]
    fn hostile_cells(&self) -> Vec<[i32; 3]> {
        Vec::new()
    }
}
