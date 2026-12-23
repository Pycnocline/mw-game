//! 玩家快照整批替换，短距离按稳定编号插值，撤销或断开当帧消失。
use glam::{IVec3, Quat, Vec3};
use mw_graphics::players::Avatar;
use mw_net::{Aboard, LiftDir, NetSession, PlayerPose, SessionState, VisiblePlayer};
use mw_play::{Footing, VoxelGame};
use mw_player::{Medium, VoxelView};
use mw_scene::voxel::figure::Person;
use mw_world::{BlockPos, BlockRegistry};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

mod correct;
pub(super) use correct::correct;

const LEASE: Duration = Duration::from_millis(3500);

#[derive(Default)]
pub(super) struct Peers {
    connected: bool,
    visible: BTreeMap<u64, Track>,
    /// 谁手里拿着什么，物品键带 `base:`。
    held: BTreeMap<u64, String>,
}

struct Track {
    name: String,
    previous: PlayerPose,
    current: PlayerPose,
    received: Instant,
    /// 在脚下地面上走多快，格每秒。
    pace: f32,
    footing: Footing,
    /// 上次画是什么时候。
    drawn: Instant,
}

impl Peers {
    pub(super) fn connection(&mut self, state: &SessionState) {
        self.connected = matches!(state, SessionState::Connected { .. });
        if !self.connected {
            self.forget();
        }
    }

    fn forget(&mut self) {
        self.visible.clear();
        self.held.clear();
    }

    /// 服务端发来的手持名单，整份替换。
    pub(super) fn hold(&mut self, list: Vec<(u64, String)>) {
        let keyed = list
            .into_iter()
            .map(|(id, key)| (id, format!("base:{key}")));
        self.held = keyed.collect();
    }

    /// 宿主按它取第三人称的手持模型。
    pub(super) fn holding(&self) -> &BTreeMap<u64, String> {
        &self.held
    }

    /// 换维度：旧维度里的玩家不再可见，等新维度的可见集合到达。
    pub(super) fn dimension_changed(&mut self) {
        self.forget();
    }

    pub(super) fn send(&mut self, game: &VoxelGame, session: Option<&NetSession>) {
        let Some(session) = session else {
            return;
        };
        if !self.connected || !game.remote_ready() {
            self.forget();
            session.set_pose(None);
            return;
        }
        let player = game.player();
        session.set_pose(Some(PlayerPose {
            feet: player.body.pos.as_vec3().to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            aboard: game.deck_pose().map(|d| Aboard {
                space: d.space,
                feet: d.feet,
                yaw: d.yaw.rem_euclid(std::f32::consts::TAU),
                pitch: d.pitch,
            }),
            lift: game.lift_report().map(|up| match up {
                true => LiftDir::Up,
                false => LiftDir::Down,
            }),
            crouching: player.body.crouching,
        }));
    }

    pub(super) fn apply(
        &mut self,
        game: &VoxelGame,
        players: Vec<VisiblePlayer>,
        received: Instant,
    ) {
        if self.connected && received.elapsed() < LEASE {
            self.replace(game, players, received);
        }
    }

    fn replace(&mut self, game: &VoxelGame, players: Vec<VisiblePlayer>, received: Instant) {
        let old = std::mem::take(&mut self.visible);
        for p in players {
            let mut t = Track {
                name: p.name,
                previous: p.pose,
                current: p.pose,
                received,
                pace: 0.,
                footing: Footing::default(),
                drawn: received,
            };
            if let Some(prev) = old.get(&p.id) {
                (t.footing, t.drawn) = (prev.footing, prev.drawn);
                let step = Step::between(game, &prev.current, &p.pose);
                let delta = step.to - step.from;
                let apart = received.saturating_duration_since(prev.received);
                if delta.length() < 3. && apart < Duration::from_millis(400) {
                    t.previous = prev.current;
                    // 步子按格子坐标里走了多远算，环或车带着人走不迈腿。
                    t.pace = (delta.x.hypot(delta.z) / apart.as_secs_f32().max(0.04)).min(8.);
                }
            }
            self.visible.insert(p.id, t);
        }
    }

    /// 看得见的其他玩家：身体怎么画，和头顶姓名挂在哪。
    pub(super) fn visible(
        &mut self,
        game: &VoxelGame,
        eye: Vec3,
    ) -> (Vec<Person>, Vec<Avatar<'_>>) {
        self.visible
            .iter_mut()
            .filter_map(|(&id, t)| {
                if t.received.elapsed() >= LEASE {
                    return None;
                }
                let alpha = (t.received.elapsed().as_secs_f32() / 0.08).min(1.);
                let step = Step::between(game, &t.previous, &t.current);
                let (feet, ground) = step.at(game, alpha);
                let yaw = step.yaw[1] - step.yaw[0];
                let yaw = step.yaw[0] + yaw.sin().atan2(yaw.cos()) * alpha;
                let now = Instant::now();
                let dt = now.duration_since(std::mem::replace(&mut t.drawn, now));
                let (turn, yaw) = t.footing.follow(ground, yaw, dt.as_secs_f32());
                let head = feet + turn * Vec3::Y * 1.6;
                let delta = head - eye;
                let distance = delta.length();
                let cell = feet.floor().as_ivec3();
                if distance < 0.5
                    || distance > game.view_distance() as f32 * 16.
                    || (step.deck.is_none()
                        && game.block(BlockPos::new(cell.x, cell.y, cell.z)).is_none())
                {
                    return None;
                }
                let show = distance <= 40.
                    && mw_player::raycast(&Occlusion(game), eye, delta, distance).is_none();
                // 协议只带位置和朝向：游泳按身处的方块推断，跳和落由竖直移动推断。
                let wet = step.deck.is_none() && in_water(game, feet + Vec3::Y * 0.6);
                let person = Person {
                    turn,
                    pace: Some(t.pace),
                    held: self.held.get(&id).map(|key| game.held_shape_of(key)),
                    pitch: step.pitch[0] + (step.pitch[1] - step.pitch[0]) * alpha,
                    swimming: wet,
                    ..Person::standing(id, feet, yaw)
                };
                let label = show.then_some(t.name.as_str());
                Some((
                    person,
                    Avatar {
                        feet: feet.into(),
                        turn,
                        label,
                    },
                ))
            })
            .unzip()
    }
}

/// 一名玩家两次快照之间怎么走。站在同一个会动的结构上时用格子坐标，跟着画面里的环或车走，
/// 不然结构一快人就滑到外面。
struct Step {
    deck: Option<u32>,
    from: Vec3,
    to: Vec3,
    yaw: [f32; 2],
    pitch: [f32; 2],
}

impl Step {
    fn between(game: &VoxelGame, a: &PlayerPose, b: &PlayerPose) -> Self {
        let world = Self {
            deck: None,
            from: a.feet.into(),
            to: b.feet.into(),
            yaw: [a.yaw, b.yaw],
            pitch: [a.pitch, b.pitch],
        };
        let shown = |b: &Aboard| game.deck_point(b.space, b.feet).is_some();
        let Some(on) = b.aboard.filter(shown) else {
            return world;
        };
        let was = a.aboard.filter(|a| a.space == on.space).unwrap_or(on);
        let (from, to) = (Vec3::from(was.feet), Vec3::from(on.feet));
        let step = Self {
            deck: Some(on.space),
            from,
            to,
            ..world
        };
        // 环上和车上的人都随脚下的地面歪，朝向用格子里的。
        match game.deck_tilt(on.space, on.feet) {
            Some(_) => Self {
                to: game.deck_near(on.space, from, to),
                yaw: [was.yaw, on.yaw],
                pitch: [was.pitch, on.pitch],
                ..step
            },
            None => step,
        }
    }

    /// 走到 `alpha` 时在主世界的位置，以及脚下的歪斜。
    fn at(&self, game: &VoxelGame, alpha: f32) -> (Vec3, Quat) {
        let at = self.from.lerp(self.to, alpha);
        let on = |key| {
            Some((
                game.deck_point(key, at.into())?.as_vec3(),
                game.deck_tilt(key, at.into()),
            ))
        };
        let (feet, turn) = self.deck.and_then(on).unwrap_or((at, None));
        (feet, turn.unwrap_or(Quat::IDENTITY))
    }
}

fn in_water(game: &VoxelGame, at: Vec3) -> bool {
    let c = at.floor().as_ivec3();
    let block = game.block(BlockPos::new(c.x, c.y, c.z));
    block
        .and_then(|id| game.registry().def(id))
        .is_some_and(|d| d.name.starts_with("base:water"))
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
        let cfg = mw_stream::StreamConfig::default();
        let game = VoxelGame::open(None, 1, cfg).unwrap();
        let mut peers = Peers::default();
        let user = VisiblePlayer {
            id: 5,
            name: "林间".into(),
            pose: PlayerPose::default(),
        };
        peers.replace(&game, vec![user.clone()], Instant::now());
        peers.replace(&game, vec![user.clone()], Instant::now());
        assert_eq!(peers.visible.len(), 1);
        peers.replace(&game, Vec::new(), Instant::now());
        assert!(peers.visible.is_empty());
        peers.replace(&game, vec![user], Instant::now());
        peers.connection(&SessionState::Connecting);
        assert!(peers.visible.is_empty());
    }
}

#[cfg(all(test, feature = "factory"))]
mod deck_live;
