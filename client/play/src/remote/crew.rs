//! 联机的工程单位：命令只发给服务端，飞行机和工程车的位置随生物分区送来，这里只留着画。

use super::RemoteCmd;
use crate::remote_life::{chunk, RemoteActor};
use crate::VoxelGame;
use glam::DVec3;
use mw_crew::{is_working, Order, DRONE_KIND, TRUCK_KIND};
use mw_world::ChunkPos;
use std::collections::BTreeMap;

/// 一台单位最近两次报来的位置。
#[derive(Clone, Copy, Debug)]
struct Unit {
    truck: bool,
    from: [i32; 3],
    to: [i32; 3],
    working: bool,
}

/// 看得见的工程单位，按生物编号。
#[derive(Default)]
pub(crate) struct Units {
    now: BTreeMap<u64, Unit>,
    before: BTreeMap<u64, Unit>,
}

impl Units {
    /// 新的一份可见生物到了：旧位置留作插值起点。
    pub(crate) fn begin(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    /// 是工程单位就收下。
    pub(crate) fn take(&mut self, actor: &RemoteActor) -> bool {
        let truck = actor.kind == TRUCK_KIND;
        if !truck && actor.kind != DRONE_KIND {
            return false;
        }
        let from = self.before.get(&actor.id).map_or(actor.pos_mm, |u| u.to);
        self.now.insert(
            actor.id,
            Unit {
                truck,
                from,
                to: actor.pos_mm,
                working: is_working(actor.yaw_mdeg),
            },
        );
        true
    }

    /// 这个区块看不见了。
    pub(crate) fn forget(&mut self, pos: ChunkPos) {
        self.now.retain(|_, u| chunk(u.to) != pos);
    }
}

impl VoxelGame {
    /// 把在 `post`（指挥台，搭建时是控制器）下的工程命令交给服务端裁决。
    /// 单机里没有作用，返回 `false`。
    pub fn request_crew(&mut self, post: [i32; 3], order: Order) -> bool {
        self.push_remote_use(RemoteCmd::Crew { post, order });
        self.remote_life.is_some()
    }

    /// 服务端报来的工程车或飞行机：插值后的位置与是否正在施工。
    pub(crate) fn remote_crew(&self, trucks: bool) -> impl Iterator<Item = (DVec3, bool)> + '_ {
        self.remote_life.iter().flat_map(move |life| {
            let units = life.crew.now.values().filter(move |u| u.truck == trucks);
            units.map(|u| {
                let [from, to] = [u.from, u.to].map(|p| DVec3::from_array(p.map(|v| v as f64)));
                (from.lerp(to, f64::from(life.blend())) / 1000., u.working)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::remote;
    use super::*;
    use mw_command::Area;
    use mw_crew::{working_mark, Job};
    use mw_world::environment::Environment;

    fn show(game: &mut VoxelGame, serial: u64, units: &[(u64, &str, i32, bool)]) {
        let actors = units.iter().map(|&(id, kind, x, working)| RemoteActor {
            id,
            kind: kind.to_owned(),
            pos_mm: [x, 18_000, 500],
            vel_mm_s: [0; 3],
            yaw_mdeg: working_mark(working),
            hurt_seq: 0,
        });
        game.apply_remote_wildlife(serial, 1, Environment::new(24_000).unwrap(), actors);
    }

    #[test]
    fn units_glide_between_reports_and_leave_with_their_chunk() {
        let mut game = remote();
        show(
            &mut game,
            1,
            &[(1, DRONE_KIND, 1000, false), (2, TRUCK_KIND, 500, true)],
        );
        show(
            &mut game,
            2,
            &[(1, DRONE_KIND, 3000, true), (2, TRUCK_KIND, 500, false)],
        );
        let life = game.remote_life.as_mut().unwrap();
        assert_eq!(life.interpolate(0.125), 0.5);
        assert!(life.records.is_empty(), "不当成生物点选");
        let drones: Vec<_> = game.crew_drones().collect();
        assert_eq!(drones, [(DVec3::new(2., 18., 0.5), true)]);
        assert_eq!(game.crew_trucks().map(|u| u.1).collect::<Vec<_>>(), [false]);
        show(&mut game, 3, &[(1, DRONE_KIND, 3000, true)]);
        assert_eq!(game.crew_trucks().count(), 0);
        game.revoke_remote_scene(ChunkPos::new(0, 1, 0));
        assert_eq!(game.crew_drones().count(), 0);
    }

    #[test]
    fn orders_are_sent_not_carried_out_here() {
        let mut game = remote();
        let area = Area {
            min: [0, 0],
            max: [3, 3],
        };
        let order = Order::Work(vec![(area, Job::Dig(2))]);
        assert!(game.request_crew([1, 2, 3], order.clone()));
        let post = [1, 2, 3];
        assert_eq!(game.remote_use_cmds(), [RemoteCmd::Crew { post, order }]);
        assert_eq!(game.crew_remaining(), 0);
    }
}
