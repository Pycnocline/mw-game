//! 震荡者自爆：贴近玩家时炸开，把半径内的其他生物水平震开，不伤人、不破坏方块，自己消失。
//! 位移由 `mw_combat::tools_hostile_fauna_later::shock_scatter` 按世界种子与游戏毫秒算出，与调用频率无关。
use mw_runtime::Coord;

use super::data::{SHOCK_MAX_SHIFT, SHOCK_RADIUS};
use super::driver::CombatHost;
use super::ground::{standable_feet, Ground};
use mw_combat::tools_hostile_fauna_later::shock_scatter;
use mw_runtime::ActorPose;

/// 一次自爆的结果，宿主落实：移除 `mob`，把 `moved` 里的生物挪到新位姿。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Burst {
    /// 自爆的震荡者编号，宿主把它从世界里拿掉。
    pub mob: u64,
    /// 炸点所在整格。
    pub at: [Coord; 3],
    /// 被震开的生物与新位姿（落点没有立足处的不动）。
    pub moved: Vec<(u64, ActorPose)>,
}

fn cell_of(pose: &ActorPose) -> [Coord; 3] {
    pose.pos_mm.map(|v| v.div_euclid(1_000))
}

impl CombatHost {
    /// 震荡者 `id` 在 `pose` 处自爆：`others` 是此刻在世的其他敌怪与位姿。
    /// 战斗状态里震荡者被移除，被震开的敌怪记新格。
    pub(super) fn shock_burst(
        &mut self,
        now_ms: u64,
        id: u64,
        pose: &ActorPose,
        others: &[(u64, ActorPose)],
        g: &dyn Ground,
    ) -> Burst {
        let at = cell_of(pose);
        let cells: Vec<_> = others
            .iter()
            .filter(|(o, _)| *o != id)
            .map(|(o, p)| (*o, cell_of(p)))
            .collect();
        let scattered = shock_scatter(
            at,
            &cells,
            SHOCK_RADIUS,
            SHOCK_MAX_SHIFT,
            self.seed(),
            now_ms,
        );
        let mut moved = Vec::new();
        for (o, to) in scattered {
            let Some(&(_, old)) = others.iter().find(|(i, _)| *i == o) else {
                continue;
            };
            let Some(feet) = standable_feet(g, to[0], to[2], to[1] + 1, 3) else {
                continue;
            };
            let [x, y, z] = feet;
            self.send(now_ms, &format!("move {o} {x} {y} {z}"));
            moved.push((
                o,
                ActorPose {
                    pos_mm: [x * 1_000 + 500, y * 1_000, z * 1_000 + 500],
                    vel_mm_s: [0; 3],
                    ..old
                },
            ));
        }
        self.send(now_ms, &format!("despawn {id}"));
        Burst { mob: id, at, moved }
    }
}
