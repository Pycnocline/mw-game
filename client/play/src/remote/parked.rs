//! 联机时自己坐的和刚下来的载具照本机算的摆：服务端发来的位置在慢线路上要晚好几秒，
//! 照它摆，车会在下来的一刻跳回老远以外。
use crate::remote_life::RemoteActor;
use crate::VoxelGame;
use mw_runtime::ActorPose;
use mw_scene::voxel::actors::ActorRenderInstance;

/// 服务端说的和本机差到这么近就算跟上了，毫米。
const NEAR_MM: f64 = 300.0;
/// 一直对不上时最多照本机的摆多久，秒。
const PATIENCE: f32 = 15.0;

/// 刚下来的那辆。
pub(crate) struct Parked {
    id: u64,
    pose: ActorPose,
    left: f32,
}

impl Parked {
    /// 又过了 `dt` 秒；等太久就不等了。
    pub(crate) fn wait(mut self, dt: f32) -> Option<Self> {
        self.left -= dt;
        (self.left > 0.0).then_some(self)
    }

    /// 服务端发来 `a`：还没跟上就换成本机的位置，返回 `true`；跟上了返回 `false`。
    fn hold(&self, a: &mut RemoteActor) -> bool {
        let far = |i: usize| f64::from(self.pose.pos_mm[i]) - f64::from(a.pos_mm[i]);
        let away = (0..3).map(|i| far(i).powi(2)).sum::<f64>().sqrt();
        if away <= NEAR_MM {
            return false;
        }
        a.pos_mm = self.pose.pos_mm;
        a.yaw_mdeg = self.pose.yaw_mdeg;
        true
    }
}

/// 收到一只生物的位置时先过一遍。
pub(crate) fn hold(parked: &mut Option<Parked>, a: &mut RemoteActor) {
    if parked.as_ref().is_some_and(|p| p.id == a.id && !p.hold(a)) {
        *parked = None;
    }
}

impl VoxelGame {
    /// 联机时从 `id` 上下来，它停在 `pose`。
    pub(crate) fn park_remote(&mut self, id: u64, pose: ActorPose) {
        let Some(life) = &mut self.remote_life else {
            return;
        };
        life.put(id, pose);
        self.vehicles.parked = Some(Parked {
            id,
            pose,
            left: PATIENCE,
        });
    }

    /// 自己坐着的按本机状态画，不等服务端回传。
    pub(crate) fn place_ridden_boat(&self, all: &mut [ActorRenderInstance]) {
        let Some((id, pos, yaw)) = self.ridden_pose() else {
            return;
        };
        for a in all.iter_mut().filter(|a| a.id == id) {
            (a.pos, a.yaw) = (pos, yaw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(x: i32) -> RemoteActor {
        RemoteActor {
            id: 7,
            kind: "base:boat".into(),
            pos_mm: [x, 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
            hurt_seq: 0,
        }
    }

    #[test]
    fn a_left_boat_stays_where_it_was_until_the_server_catches_up() {
        let pose = ActorPose {
            pos_mm: [50_000, 0, 0],
            vel_mm_s: [0; 3],
            yaw_mdeg: 90_000,
        };
        let mut parked = Some(Parked {
            id: 7,
            pose,
            left: PATIENCE,
        });
        let mut old = told(1_000);
        hold(&mut parked, &mut old);
        assert_eq!((old.pos_mm, old.yaw_mdeg), ([50_000, 0, 0], 90_000));
        let mut now = told(49_900);
        hold(&mut parked, &mut now);
        assert_eq!(now.pos_mm, [49_900, 0, 0]);
        // 之后别人开走，照服务端的。
        let mut gone = told(80_000);
        hold(&mut parked, &mut gone);
        assert_eq!(gone.pos_mm, [80_000, 0, 0]);
    }

    #[test]
    fn it_does_not_wait_forever() {
        let pose = ActorPose {
            pos_mm: [0; 3],
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        };
        let p = Parked {
            id: 7,
            pose,
            left: PATIENCE,
        };
        let p = p.wait(PATIENCE - 1.0).expect("还在等");
        assert!(p.wait(2.0).is_none());
    }
}
