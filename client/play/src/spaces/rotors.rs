//! 熔星炉成形后原地转的两道斜环。
//!
//! 它们不存盘：有没有看熔炉是否成形，转到哪看游戏时间，读档后自然接上。方块不能挖放，人碰到
//! 会被推开，踩上去也不跟着走。所有熔炉共用同一份方块和网格。
use super::draw::{placement, SpaceDraws, SpaceFrame};
use super::SpaceHost;
use crate::game::VoxelGame;
use mw_mod_structure::{Facing, Rotor, STAR_FORGE_CORE, STAR_FORGE_ROTORS};
use mw_motion::{Act, Drive, Pose, Quat, Rig, Seat, Time};
use mw_scene::voxel::{ChunkMesh, SpaceId};
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SpaceKey, Spaces};
use mw_space_walk::Nearby;
use mw_stream::{mesh_part, SlotMap};
use mw_world::{
    BlockId, BlockPos, Chunk, ChunkMesher, ChunkPos, FloodLight, GreedyMesher, LightEngine,
    Registry, World, AIR,
};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

/// 从这里起编号，避开存盘的空间。
const FIRST_KEY: u32 = 1 << 31;

type Cells = Vec<([i32; 3], BlockId)>;

enum Look {
    /// 后台在建网格。
    Building(Receiver<Vec<ChunkMesh>>),
    Ready(Vec<ChunkMesh>),
    /// 建不出来，这一道只能碰到、看不见。
    Failed,
}

/// 一道斜环的方块和网格，各座熔炉共用。
struct Part {
    cells: SpaceKey,
    look: Look,
}

/// 一座熔炉上的一道斜环。
struct Turner {
    key: SpaceKey,
    part: usize,
    pose: Pose,
    /// 渲染器上已经有它。
    shown: bool,
    /// 网格已经交给渲染器。
    sent: bool,
}

/// 一个维度里全部熔炉的斜环。
#[derive(Default)]
pub(super) struct Rotors {
    store: Spaces,
    /// 第一座熔炉成形时才建。
    parts: Vec<Part>,
    forges: BTreeMap<BlockPos, (Facing, Vec<Turner>)>,
    made: u32,
    /// 拆掉的，等渲染器撤下。
    gone: Vec<SpaceId>,
}

/// 斜环在某一刻的姿态。
fn pose(rotor: &Rotor, controller: BlockPos, facing: Facing, now_ms: u64) -> Option<Pose> {
    let core = controller.offset(facing.rotate(STAR_FORGE_CORE));
    let yaw = match facing {
        Facing::North => 0.0,
        Facing::East => -FRAC_PI_2,
        Facing::South => 2.0 * FRAC_PI_2,
        Facing::West => FRAC_PI_2,
    };
    let tilt = Quat::about(rotor.tilt_axis, rotor.tilt_degrees.to_radians());
    let seat = Seat {
        at: [core.x, core.y, core.z].map(|v| f64::from(v) + 0.5),
        turn: Quat::about([0.0, 1.0, 0.0], yaw).then_inner(tilt),
    };
    let drive = Drive::steady(0, 0.0, 1.0 / rotor.lap_seconds);
    let mut rig = Rig::new();
    let id = rig.add(None, seat, Act::Spin(rotor.axis), drive).ok()?;
    rig.pose(id, Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX)))
}

/// 单独放在一片空地里算光照、建网格。
fn mesh(cells: &Cells, registry: &Registry, slots: &SlotMap) -> Vec<ChunkMesh> {
    let own: BTreeSet<ChunkPos> = cells
        .iter()
        .map(|&([x, y, z], _)| BlockPos::new(x, y, z).chunk())
        .collect();
    let mut world = World::new();
    let around = |c: &ChunkPos| {
        let c = *c;
        (0..27).map(move |i| ChunkPos::new(c.x + i % 3 - 1, c.y + i / 3 % 3 - 1, c.z + i / 9 - 1))
    };
    for c in own.iter().flat_map(around).collect::<BTreeSet<_>>() {
        world.insert_chunk(c, Chunk::filled(AIR));
    }
    for &([x, y, z], id) in cells {
        world.set_block_with(BlockPos::new(x, y, z), id, registry);
    }
    FloodLight.update(&mut world, registry);
    let mut out = Vec::new();
    for c in own {
        let mut mesh = GreedyMesher.mesh(&world, registry, c);
        GreedyMesher.decorate(c, &mut mesh);
        out.push(ChunkMesh {
            key: [c.x, c.y, c.z],
            revision: 1,
            // 移动的灯还不投影子。
            lamps: Vec::new(),
            opaque: mesh_part(&mesh.opaque, &**slots, None),
            translucent: mesh_part(&mesh.translucent, &**slots, None),
        });
    }
    out
}

fn begin(cells: Cells, registry: Arc<Registry>, slots: Option<SlotMap>) -> Look {
    let Some(slots) = slots else {
        return Look::Failed;
    };
    let (send, done) = sync_channel(1);
    // 发不出去说明这局已经关了，没人要结果。
    let job = move || drop(send.send(mesh(&cells, &registry, &slots)));
    let thread = std::thread::Builder::new().name("rotor-mesh".into());
    match thread.spawn(job) {
        Ok(_) => Look::Building(done),
        Err(e) => {
            eprintln!("建斜环网格的线程起不来：{e}");
            Look::Failed
        }
    }
}

impl Rotors {
    pub fn is_empty(&self) -> bool {
        self.forges.is_empty()
    }

    /// 跟上成形的熔炉，并转到这一刻的角度。
    fn follow(
        &mut self,
        formed: &[(BlockPos, Facing)],
        now_ms: u64,
        registry: &Arc<Registry>,
        slots: Option<&SlotMap>,
    ) {
        let gone = &mut self.gone;
        self.forges.retain(|at, (facing, turners)| {
            let kept = formed.contains(&(*at, *facing));
            if !kept {
                gone.extend(turners.iter().filter(|t| t.shown).map(|t| SpaceId(t.key.0)));
            }
            kept
        });
        if !formed.is_empty() && self.parts.is_empty() {
            self.parts = STAR_FORGE_ROTORS
                .iter()
                .map(|rotor| {
                    let cells = rotor.cells(&**registry).unwrap_or_else(|| {
                        eprintln!("方块表缺熔星炉斜环 {} 的方块", rotor.id);
                        Vec::new()
                    });
                    let key = self.store.create(None);
                    if let Some(space) = self.store.get_mut(key) {
                        for &([x, y, z], id) in &cells {
                            space.set(BlockPos::new(x, y, z), id);
                        }
                    }
                    Part {
                        cells: key,
                        look: begin(cells, registry.clone(), slots.cloned()),
                    }
                })
                .collect();
        }
        for &(at, facing) in formed {
            let made = &mut self.made;
            let (_, turners) = self.forges.entry(at).or_insert_with(|| {
                let turners = (0..STAR_FORGE_ROTORS.len()).map(|part| {
                    *made += 1;
                    Turner {
                        key: SpaceKey(FIRST_KEY + *made),
                        part,
                        pose: Pose::REST,
                        shown: false,
                        sent: false,
                    }
                });
                (facing, turners.collect())
            });
            for t in turners {
                if let Some(now) = pose(&STAR_FORGE_ROTORS[t.part], at, facing, now_ms) {
                    t.pose = now;
                }
            }
        }
    }

    fn turners(&self) -> impl Iterator<Item = &Turner> {
        self.forges.values().flat_map(|(_, turners)| turners)
    }

    /// 走路时要避开的斜环。
    pub fn nearby(&self) -> impl Iterator<Item = Nearby<'_>> {
        self.turners().filter_map(|t| {
            Some(Nearby {
                key: t.key,
                space: self.store.get(self.parts.get(t.part)?.cells)?,
                placed: Placed {
                    grid: Grid::Straight,
                    pose: t.pose,
                },
                hold: Hold::Never,
                priority: 0,
            })
        })
    }

    /// 渲染器要撤下全部斜环，例如换了维度。换回来时重发，不重建。
    pub fn withdraw(&mut self) -> Vec<SpaceId> {
        let mut out = std::mem::take(&mut self.gone);
        for t in self.forges.values_mut().flat_map(|(_, turners)| turners) {
            t.sent = false;
            if std::mem::take(&mut t.shown) {
                out.push(SpaceId(t.key.0));
            }
        }
        out
    }

    fn paint(&mut self, out: &mut SpaceDraws) {
        out.gone.append(&mut self.gone);
        for part in &mut self.parts {
            if let Look::Building(done) = &part.look {
                match done.try_recv() {
                    Ok(meshes) => part.look = Look::Ready(meshes),
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => part.look = Look::Failed,
                }
            }
        }
        for t in self.forges.values_mut().flat_map(|(_, turners)| turners) {
            let meshes = match &self.parts[t.part].look {
                Look::Ready(meshes) if !std::mem::replace(&mut t.sent, true) => meshes.clone(),
                _ => Vec::new(),
            };
            out.frames.push(SpaceFrame {
                id: SpaceId(t.key.0),
                place: placement(&t.pose),
                cut: !std::mem::replace(&mut t.shown, true),
                bend: None,
                meshes,
                removed: Vec::new(),
            });
        }
    }
}

impl SpaceHost {
    pub(super) fn paint_rotors(&mut self, out: &mut SpaceDraws) {
        self.rotors.paint(out);
    }
}

impl VoxelGame {
    /// 每帧走路之前调用：斜环跟上成形的熔炉和这一刻的角度。
    pub(super) fn turn_rotors(&mut self, now_ms: u64) {
        let factory = self.dim.simulation.state().factory.as_ref();
        let formed = match &self.dim.spaces.told {
            Some(told) => told.forges.clone(),
            None => factory.map_or_else(Vec::new, |f| f.star_forges.formed()),
        };
        let host = &mut self.dim.spaces;
        let slots = host.painter.slots();
        host.rotors.follow(&formed, now_ms, &self.registry, slots);
    }
}

#[cfg(test)]
mod tests;
