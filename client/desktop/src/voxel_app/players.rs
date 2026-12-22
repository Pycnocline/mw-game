//! 玩家快照整批替换，短距离按稳定编号插值，撤销或断开当帧消失。
use glam::{IVec3, Vec3};
use mw_graphics::players::Avatar;
use mw_net::{Aboard, NetSession, PlayerPose, SessionState, VisiblePlayer};
use mw_play::VoxelGame;
use mw_player::{Medium, VoxelView};
use mw_world::{BlockPos, BlockRegistry};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

const LEASE: Duration = Duration::from_millis(3500);

#[derive(Default)]
pub(super) struct Peers {
    connected: bool,
    visible: BTreeMap<u64, Track>,
}

struct Track {
    name: String,
    previous: PlayerPose,
    current: PlayerPose,
    received: Instant,
    phase: f32,
    stride: f32,
}

impl Peers {
    pub(super) fn connection(&mut self, state: &SessionState) {
        self.connected = matches!(state, SessionState::Connected { .. });
        if !self.connected {
            self.visible.clear();
        }
    }

    /// 换维度：旧维度里的玩家不再可见，等新维度的可见集合到达。
    pub(super) fn dimension_changed(&mut self) {
        self.visible.clear();
    }

    pub(super) fn send(&mut self, game: &VoxelGame, session: Option<&NetSession>) {
        let Some(session) = session else {
            return;
        };
        if !self.connected || !game.remote_ready() {
            self.visible.clear();
            session.set_pose(None);
            return;
        }
        let player = game.player();
        session.set_pose(Some(PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            aboard: game.deck_pose().map(|d| Aboard {
                space: d.space,
                feet: d.feet,
                yaw: d.yaw,
                pitch: d.pitch,
            }),
        }));
    }

    pub(super) fn apply(
        &mut self,
        game: &mut VoxelGame,
        correction: Option<PlayerPose>,
        players: Vec<VisiblePlayer>,
        received: Instant,
    ) {
        if !self.connected || received.elapsed() >= LEASE {
            return;
        }
        if let Some(pose) = correction {
            game.correct_position(pose.feet, pose.aboard.map(|a| (a.space, a.feet)));
        }
        self.replace(players, received);
    }

    fn replace(&mut self, players: Vec<VisiblePlayer>, received: Instant) {
        let old = std::mem::take(&mut self.visible);
        for p in players {
            let mut t = Track {
                name: p.name,
                previous: p.pose,
                current: p.pose,
                received,
                phase: 0.,
                stride: 0.,
            };
            if let Some(prev) = old.get(&p.id) {
                let delta = Vec3::from(p.pose.feet) - Vec3::from(prev.current.feet);
                if delta.length() < 3.
                    && received.saturating_duration_since(prev.received)
                        < Duration::from_millis(400)
                {
                    t.previous = prev.current;
                    t.stride = delta.x.hypot(delta.z);
                    t.phase = prev.phase;
                }
            }
            t.phase += t.stride * 3.5;
            self.visible.insert(p.id, t);
        }
    }

    pub(super) fn avatars(&self, game: &VoxelGame, eye: Vec3) -> Vec<Avatar<'_>> {
        self.visible
            .iter()
            .filter_map(|(&id, t)| {
                if t.received.elapsed() >= LEASE {
                    return None;
                }
                let alpha = (t.received.elapsed().as_secs_f32() / 0.08).min(1.);
                let feet = place(game, &t.previous, &t.current, alpha);
                let head = feet + Vec3::Y * 1.6;
                let delta = head - eye;
                let distance = delta.length();
                let cell = feet.floor().as_ivec3();
                if distance < 0.5
                    || distance > game.view_distance() as f32 * 16.
                    || game.block(BlockPos::new(cell.x, cell.y, cell.z)).is_none()
                {
                    return None;
                }
                let show = distance <= 40.
                    && mw_player::raycast(&Occlusion(game), eye, delta, distance).is_none();
                let yaw = t.current.yaw - t.previous.yaw;
                Some(Avatar {
                    id,
                    feet,
                    yaw: t.previous.yaw + yaw.sin().atan2(yaw.cos()) * alpha,
                    pitch: t.previous.pitch + (t.current.pitch - t.previous.pitch) * alpha,
                    swing: (t.phase - (1. - alpha) * t.stride * 3.5).sin() * t.stride.min(0.55),
                    label: show.then_some(t.name.as_str()),
                })
            })
            .collect()
    }
}

/// 人画在哪。站在载具上的跟着画面里的车走，不然车一快人就滑到车外面。
fn place(game: &VoxelGame, from: &PlayerPose, to: &PlayerPose, alpha: f32) -> Vec3 {
    let deck = to.aboard.and_then(|b| {
        let a = from.aboard.filter(|a| a.space == b.space).unwrap_or(b);
        let feet = Vec3::from(a.feet).lerp(b.feet.into(), alpha);
        game.deck_point(b.space, feet.to_array())
    });
    deck.unwrap_or_else(|| Vec3::from(from.feet).lerp(to.feet.into(), alpha))
}

struct Occlusion<'a>(&'a VoxelGame);
impl VoxelView for Occlusion<'_> {
    fn medium(&self, cell: IVec3) -> Medium {
        if self
            .0
            .block(BlockPos::new(cell.x, cell.y, cell.z))
            .is_some_and(|id| !self.0.registry().is_opaque(id))
        {
            Medium::Air
        } else {
            Medium::Solid
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacement_and_disconnect_remove_old_tracks() {
        let mut peers = Peers::default();
        let user = VisiblePlayer {
            id: 5,
            name: "林间".into(),
            pose: PlayerPose::default(),
        };
        peers.replace(vec![user.clone()], Instant::now());
        peers.replace(vec![user.clone()], Instant::now());
        assert_eq!(peers.visible.len(), 1);
        peers.replace(Vec::new(), Instant::now());
        assert!(peers.visible.is_empty());
        peers.replace(vec![user], Instant::now());
        peers.connection(&SessionState::Connecting);
        assert!(peers.visible.is_empty());
    }
}
