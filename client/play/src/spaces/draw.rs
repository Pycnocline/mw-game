//! 附着空间的画面：建网格，给出每个空间这一帧画在哪。渲染器照单上传，不认识载具。
use super::shell::{around, Shell};
use super::{Outlook, SpaceHost};
use crate::game::VoxelGame;
use glam::{DQuat, DVec3, Vec3};
use mw_landmark::detail;
use mw_motion::Pose;
use mw_scene::voxel::{ChunkMesh, Placement, RingBend, SpaceId};
use mw_space_store::SpaceKey;
use mw_stream::{mesh_part, SlotMap};
use mw_world::{ChunkMesher, ChunkPos, GreedyMesher, Light, LodMesher, World};
use std::collections::{BTreeMap, BTreeSet};

/// 放回世界以后再画几帧，等世界那边的网格建好，免得闪一下。
const LINGER: u8 = 8;
/// 周围亮度差到这么多级才重建网格。
const NOTICE: u8 = 2;
/// 每帧最多几辆载具换档。
const SWAPS: u8 = 2;

/// 一个空间这一帧的画面。
pub struct SpaceFrame {
    pub id: SpaceId,
    pub place: Placement,
    /// 和上一帧接不上，这一帧不算运动。
    pub cut: bool,
    /// 太远或融进雾里，这一帧不画；网格留在渲染器上。
    pub hidden: bool,
    /// 弯成大环的空间给出尺寸，平直的为 `None`。
    pub bend: Option<RingBend>,
    pub meshes: Vec<ChunkMesh>,
    pub removed: Vec<[i32; 3]>,
}

/// 全部空间这一帧的画面。先去掉 `gone`，再处理 `frames`。
#[derive(Default)]
pub struct SpaceDraws {
    pub gone: Vec<SpaceId>,
    pub frames: Vec<SpaceFrame>,
}

/// 渲染器上已有的一个空间。
struct Drawn {
    chunks: BTreeSet<ChunkPos>,
    place: Placement,
    light: Light,
    /// 网格用的是 [`detail::STEPS`] 里的第几档。
    level: usize,
    /// 空间没了以后还画几帧。
    linger: u8,
}

/// 画面这一侧记住的东西。
#[derive(Default)]
pub(super) struct Painter {
    slots: Option<SlotMap>,
    drawn: BTreeMap<SpaceKey, Drawn>,
    revision: u64,
    /// 太远或融进雾里、不更新的载具。
    asleep: BTreeSet<SpaceKey>,
}

impl Painter {
    pub fn slots(&self) -> Option<&SlotMap> {
        self.slots.as_ref()
    }

    pub fn new(slots: SlotMap) -> Self {
        Self {
            slots: Some(slots),
            ..Self::default()
        }
    }
}

pub(super) fn placement(pose: &Pose) -> Placement {
    Placement {
        at: DVec3::from(pose.at),
        turn: DQuat::from_array(pose.turn.0).normalize(),
    }
}

impl SpaceHost {
    /// 换维度时渲染器上要撤下的空间。换回来以后会重新上传。
    pub(crate) fn withdraw(&mut self) -> Vec<SpaceId> {
        let drawn = std::mem::take(&mut self.painter.drawn);
        let mut gone = self.looks.withdraw();
        gone.extend(drawn.into_keys().map(|k| SpaceId(k.0)));
        #[cfg(feature = "factory")]
        gone.extend(self.rotors.withdraw());
        #[cfg(feature = "factory")]
        gone.extend(self.landmarks.iter_mut().flat_map(|l| l.withdraw()));
        gone.extend(self.frontier.withdraw());
        gone
    }

    /// 一辆载具画多亮，0..=255：方块光、天光。
    pub(super) fn light_of(&self, key: SpaceKey) -> [u8; 2] {
        let drawn = self.painter.drawn.get(&key);
        drawn.map_or([0, 255], |d| [d.light.block * 17, d.light.sky * 17])
    }

    /// 载具远得看不见，车轮和桨也不用画。
    pub(super) fn asleep(&self, key: SpaceKey) -> bool {
        self.painter.asleep.contains(&key)
    }

    fn paint(&mut self, world: &World, out: &mut SpaceDraws) {
        let Some(slots) = self.painter.slots.clone() else {
            return;
        };
        self.paint_rings(&*slots, out);
        self.paint_vehicles(world, &slots, out);
    }

    fn paint_vehicles(&mut self, world: &World, slots: &SlotMap, out: &mut SpaceDraws) {
        let (Some(yard), Some(registry)) = (&self.yard, &self.registry) else {
            return;
        };
        let keys: Vec<SpaceKey> = yard.fleet.keys().collect();
        let mut swaps = SWAPS;
        self.painter
            .asleep
            .retain(|k| yard.fleet.pose(*k).is_some());
        for key in keys {
            let (Some(pose), Some(bounds)) = (yard.fleet.shown(key), yard.fleet.bounds(key)) else {
                continue;
            };
            let Some(space) = self.spaces.get_mut(key) else {
                continue;
            };
            let place = placement(&pose);
            let size = Vec3::from(std::array::from_fn(|i| {
                (bounds.1[i] - bounds.0[i] + 1) as f32
            }));
            let far = self.outlook.eye.distance(place.at.as_vec3()) - size.length();
            if !detail::seen(far, size.length(), self.outlook.sight) {
                // 改过的方块留在 `space` 里，看得见时再补。
                self.painter.asleep.insert(key);
                if let Some(drawn) = self.painter.drawn.get_mut(&key) {
                    drawn.place = place;
                    out.frames.push(still(key, place, true));
                }
                continue;
            }
            self.painter.asleep.remove(&key);
            let dirty = space.take_dirty();
            space.take_changes();
            let light = around(world, registry, &pose, bounds);
            let fresh = !self.painter.drawn.contains_key(&key);
            let drawn = self.painter.drawn.entry(key).or_insert_with(|| Drawn {
                chunks: BTreeSet::new(),
                place,
                light,
                level: 0,
                linger: LINGER,
            });
            drawn.place = place;
            let dim = light.sky.abs_diff(drawn.light.sky) >= NOTICE
                || light.block.abs_diff(drawn.light.block) >= NOTICE;
            let mut level = detail::level(far, drawn.level);
            // 一队车同时跨过分界时分几帧换。
            if !fresh && level != drawn.level {
                match swaps {
                    0 => level = drawn.level,
                    _ => swaps -= 1,
                }
            }
            let swapped = std::mem::replace(&mut drawn.level, level) != level;
            let mut frame = still(key, place, false);
            frame.cut = fresh;
            let todo: Vec<ChunkPos> = if fresh || dim || swapped {
                drawn.light = light;
                chunks(bounds).chain(drawn.chunks.iter().copied()).collect()
            } else {
                dirty
            };
            self.restaged.extend(todo.iter().map(|c| (key, *c)));
            let shell = Shell {
                space,
                registry,
                hidden: &yard.hidden,
                light: drawn.light,
                top: bounds.1[1],
            };
            for c in BTreeSet::from_iter(todo) {
                let mesh = if level == 0 {
                    let mut mesh = GreedyMesher.mesh(&shell, &**registry, c);
                    GreedyMesher.decorate(c, &mut mesh);
                    mesh
                } else {
                    LodMesher::new(detail::STEPS[level]).mesh(&shell, &**registry, c)
                };
                let part = |m| mesh_part(m, &**slots, None);
                let (opaque, translucent) = (part(&mesh.opaque), part(&mesh.translucent));
                let at = [c.x, c.y, c.z];
                if opaque.is_empty() && translucent.is_empty() {
                    if drawn.chunks.remove(&c) {
                        frame.removed.push(at);
                    }
                    continue;
                }
                drawn.chunks.insert(c);
                self.painter.revision += 1;
                frame.meshes.push(ChunkMesh {
                    key: at.map(i64::from),
                    revision: self.painter.revision,
                    opaque,
                    translucent,
                    lamps: Vec::new(),
                });
            }
            out.frames.push(frame);
        }
        self.painter.drawn.retain(|key, d| {
            if yard.fleet.pose(*key).is_some() {
                return true;
            }
            d.linger = d.linger.saturating_sub(1);
            if d.linger == 0 {
                out.gone.push(SpaceId(key.0));
            } else {
                out.frames.push(still(*key, d.place, false));
            }
            d.linger > 0
        });
    }
}

/// 网格没变的一帧。
fn still(key: SpaceKey, place: Placement, hidden: bool) -> SpaceFrame {
    SpaceFrame {
        id: SpaceId(key.0),
        place,
        cut: false,
        hidden,
        bend: None,
        meshes: Vec::new(),
        removed: Vec::new(),
    }
}

/// 一个范围盖住的区块。
fn chunks((lo, hi): ([i32; 3], [i32; 3])) -> impl Iterator<Item = ChunkPos> {
    let span = |i: usize| lo[i].div_euclid(16)..=hi[i].div_euclid(16);
    let (y, z) = (span(1), span(2));
    span(0).flat_map(move |x| {
        let z = z.clone();
        y.clone()
            .flat_map(move |y| z.clone().map(move |z| ChunkPos::new(x, y, z)))
    })
}

impl VoxelGame {
    /// 附着空间和巨型建筑这一帧的画面，每帧取一次，交给渲染器。镜头在 `eye`，雾在 `sight` 格处满：
    /// 离得远的换粗网格，融进雾里的不更新。
    pub fn space_draws(&mut self, eye: Vec3, sight: f32) -> SpaceDraws {
        self.dim.spaces.outlook = Outlook { eye, sight };
        let mut out = SpaceDraws {
            gone: std::mem::take(&mut self.dims.travel.stale_spaces),
            frames: Vec::new(),
        };
        let world = self.dim.streamer.world();
        self.dim.spaces.paint(world, &mut out);
        #[cfg(feature = "factory")]
        {
            self.dim.spaces.paint_rotors(&mut out);
            (self.dim.spaces).paint_landmarks(&self.dim.streamer, &mut out);
        }
        let seed = self.seed();
        self.dim
            .spaces
            .paint_frontier(&self.generator.preset, seed, &self.dim.streamer, &mut out);
        out
    }
}
