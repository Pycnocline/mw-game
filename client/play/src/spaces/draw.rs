//! 附着空间的画面：建网格，给出每个空间这一帧画在哪。渲染器照单上传，不认识载具。
use super::SpaceHost;
use crate::game::VoxelGame;
use glam::{DQuat, DVec3};
use mw_motion::Pose;
use mw_scene::voxel::{ChunkMesh, Placement, RingBend, SpaceId};
use mw_space_store::{Space, SpaceKey};
use mw_stream::{mesh_part, SlotMap};
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, Chunk, ChunkMesher, ChunkPos, GreedyMesher,
    Light, Registry, World, AIR,
};
use std::collections::{BTreeMap, BTreeSet};

/// 放回世界以后再画几帧，等世界那边的网格建好，免得闪一下。
const LINGER: u8 = 8;
/// 周围亮度差到这么多级才重建网格。
const NOTICE: u8 = 2;
/// 头顶有遮挡的格子，天光少几级。
const SHADE: u8 = 5;

/// 一个空间这一帧的画面。
pub struct SpaceFrame {
    pub id: SpaceId,
    pub place: Placement,
    /// 和上一帧接不上，这一帧不算运动。
    pub cut: bool,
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
    /// 空间没了以后还画几帧。
    linger: u8,
}

/// 画面这一侧记住的东西。
#[derive(Default)]
pub(super) struct Painter {
    slots: Option<SlotMap>,
    drawn: BTreeMap<SpaceKey, Drawn>,
    revision: u64,
}

impl Painter {
    #[cfg(feature = "factory")]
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

/// 建网格时看到的载具：会转的部件另外画，这里当作空气；亮度取载具所在的地方。
struct Shell<'a> {
    space: &'a Space,
    registry: &'a Registry,
    hidden: &'a [BlockId],
    light: Light,
    top: i32,
}

impl Shell<'_> {
    fn covered(&self, p: BlockPos) -> bool {
        (p.y + 1..=self.top).any(|y| {
            let above = self.space.get(BlockPos::new(p.x, y, p.z));
            above != AIR && self.registry.is_opaque(above)
        })
    }
}

impl BlockAccess for Shell<'_> {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        let id = self.space.get(p);
        Some(if self.hidden.contains(&id) { AIR } else { id })
    }

    fn light(&self, p: BlockPos) -> Light {
        let sky = if self.covered(p) {
            self.light.sky.saturating_sub(SHADE)
        } else {
            self.light.sky
        };
        Light {
            sky,
            block: self.light.block,
        }
    }

    fn chunk_ref(&self, c: ChunkPos) -> Option<&Chunk> {
        let chunk = self.space.chunk_ref(c)?;
        let whole = !chunk.present().any(|id| self.hidden.contains(&id));
        whole.then_some(chunk)
    }

    fn is_uniform_air(&self, c: ChunkPos) -> bool {
        self.space.is_uniform_air(c)
    }
}

pub(super) fn placement(pose: &Pose) -> Placement {
    Placement {
        at: DVec3::from(pose.at),
        turn: DQuat::from_array(pose.turn.0).normalize(),
    }
}

/// 载具周围有多亮：中心和顶上两处取亮的。
fn around(
    world: &World,
    registry: &Registry,
    pose: &Pose,
    (lo, hi): ([i32; 3], [i32; 3]),
) -> Light {
    let mid = |i: usize| f64::from(lo[i] + hi[i] + 1) / 2.0;
    let at = |y: f64| {
        let p = pose
            .point_out([mid(0), y, mid(2)])
            .map(|v| v.floor() as i32);
        world.light_or_sky(BlockPos::new(p[0], p[1], p[2]), registry)
    };
    let (a, b) = (at(mid(1)), at(f64::from(hi[1]) + 1.5));
    Light {
        sky: a.sky.max(b.sky),
        block: a.block.max(b.block),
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
        gone
    }

    /// 一辆载具画多亮，0..=255：方块光、天光。
    pub(super) fn light_of(&self, key: SpaceKey) -> [u8; 2] {
        let drawn = self.painter.drawn.get(&key);
        drawn.map_or([0, 255], |d| [d.light.block * 17, d.light.sky * 17])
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
        for key in keys {
            let (Some(pose), Some(bounds)) = (yard.fleet.shown(key), yard.fleet.bounds(key)) else {
                continue;
            };
            let Some(space) = self.spaces.get_mut(key) else {
                continue;
            };
            let dirty = space.take_dirty();
            space.take_changes();
            let light = around(world, registry, &pose, bounds);
            let place = placement(&pose);
            let fresh = !self.painter.drawn.contains_key(&key);
            let drawn = self.painter.drawn.entry(key).or_insert_with(|| Drawn {
                chunks: BTreeSet::new(),
                place,
                light,
                linger: LINGER,
            });
            drawn.place = place;
            let dim = light.sky.abs_diff(drawn.light.sky) >= NOTICE
                || light.block.abs_diff(drawn.light.block) >= NOTICE;
            let mut frame = SpaceFrame {
                id: SpaceId(key.0),
                place,
                cut: fresh,
                bend: None,
                meshes: Vec::new(),
                removed: Vec::new(),
            };
            let todo: Vec<ChunkPos> = if fresh || dim {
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
                let mut mesh = GreedyMesher.mesh(&shell, &**registry, c);
                GreedyMesher.decorate(c, &mut mesh);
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
                    key: at,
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
                out.frames.push(SpaceFrame {
                    id: SpaceId(key.0),
                    place: d.place,
                    cut: false,
                    bend: None,
                    meshes: Vec::new(),
                    removed: Vec::new(),
                });
            }
            d.linger > 0
        });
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
    /// 附着空间这一帧的画面，每帧取一次，交给渲染器。
    pub fn space_draws(&mut self) -> SpaceDraws {
        let mut out = SpaceDraws {
            gone: std::mem::take(&mut self.dims.travel.stale_spaces),
            frames: Vec::new(),
        };
        let world = self.dim.streamer.world();
        self.dim.spaces.paint(world, &mut out);
        #[cfg(feature = "factory")]
        self.dim.spaces.paint_rotors(&mut out);
        out
    }
}
