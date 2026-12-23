//! 大环的画面：后台建好整座环的网格，之后每帧只重建改过的部分。
use super::draw::{placement, SpaceDraws, SpaceFrame};
use super::SpaceHost;
use mw_landmark::detail;
use mw_motion::Time;
use mw_ring::RingShape;
use mw_scene::voxel::{RingBend, SpaceId};
use mw_space_mesh::RingMesher;
use mw_space_store::{Change, SpaceKey};
use mw_space_walk::ring_shape_of;
use mw_world::{BlockId, BlockPos, BlockRegistry, Light, Registry};
use std::collections::BTreeMap;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

/// 每帧最多重建多少个只有光照变了的区块，每个约三分之一毫秒。刚改过的不受限。
const PER_FRAME: usize = 4;

/// 表皮底下的硬壳用哪种方块画，挖穿表皮时看得见。取内容里有的第一种。
const HULL: [&str; 2] = ["base:concrete", "base:stone"];

/// 一座环的网格做到哪一步。
enum Progress {
    /// 后台在建；期间的方块变化攒着，建好后补上。
    Building(Receiver<RingMesher>, Vec<Change>),
    Ready(Box<RingMesher>),
    /// 建不出来，这座环只能走、看不见。
    Failed,
}

/// 地形的雾在 `sight` 格处满时，大环在多远处完全融进天色。`owned` 是属于某座建筑，和建筑一起。
pub(super) fn ring_sight(sight: f32, owned: bool) -> f32 {
    sight * if owned { 1.0 } else { RingBend::CLEAR }
}

struct Look {
    progress: Progress,
    /// 渲染器上已经有这座环。
    shown: bool,
    /// 用 [`detail::STEPS`] 里的第几档。
    level: usize,
}

/// 一个维度里各座环的网格。
#[derive(Default)]
pub(super) struct Looks(BTreeMap<SpaceKey, Look>);

impl Looks {
    /// 渲染器要撤下全部环，例如换了维度。网格留着，换回来时整座重发，不重建。
    pub fn withdraw(&mut self) -> Vec<SpaceId> {
        let mut out = Vec::new();
        for (key, look) in &mut self.0 {
            if std::mem::take(&mut look.shown) {
                out.push(SpaceId(key.0));
            }
            if let Progress::Ready(mesher) = &mut look.progress {
                mesher.resend();
            }
        }
        out
    }
}

/// 在后台抄下方块、算光照。
fn begin(shape: RingShape, cells: Vec<(BlockPos, BlockId)>, registry: Arc<Registry>) -> Progress {
    let Some(hull) = HULL.iter().find_map(|name| registry.lookup(name)) else {
        eprintln!("缺少方块 {}，大环画不出来", HULL.join(" 或 "));
        return Progress::Failed;
    };
    let (send, done) = sync_channel(1);
    let job = move || {
        let mesher = RingMesher::new(shape, &cells, hull, &*registry);
        // 这局已经关了，没人要结果。
        send.send(mesher).ok();
    };
    match std::thread::Builder::new()
        .name("ring-mesh".into())
        .spawn(job)
    {
        Ok(_) => Progress::Building(done, Vec::new()),
        Err(e) => {
            eprintln!("建大环网格的线程起不来：{e}");
            Progress::Failed
        }
    }
}

/// 离环面这么近的人才用环上的光，格。
const NEAR: f64 = 8.0;

impl SpaceHost {
    /// 主世界的一点若贴着某座环的表面，那里有多亮。环的方块不在主世界里，主世界的光照不知道它。
    pub(crate) fn ring_light(&self, at: glam::Vec3) -> Option<Light> {
        let at = at.as_dvec3().to_array();
        self.looks.0.iter().find_map(|(&key, look)| {
            let Progress::Ready(mesher) = &look.progress else {
                return None;
            };
            let on = self.placed(key)?.point_in(at);
            if !(0.0..NEAR).contains(&on[1]) {
                return None;
            }
            let [x, y, z] = on.map(|v| v.floor() as i32);
            let cell = self.spaces.get(key)?.normalize(BlockPos::new(x, y, z));
            Some(mesher.light(cell))
        })
    }

    /// 大环上一格有多亮；网格还没建好时不知道。
    pub(super) fn cell_light(&self, key: SpaceKey, at: BlockPos) -> Option<Light> {
        let Progress::Ready(mesher) = &self.looks.0.get(&key)?.progress else {
            return None;
        };
        Some(mesher.light(self.spaces.get(key)?.normalize(at)))
    }

    /// 各座大环这一帧的样子。`slot` 把贴图编号换成驻留槽位。
    pub(super) fn paint_rings(&mut self, slot: &dyn Fn(u32) -> u16, out: &mut SpaceDraws) {
        let Some(registry) = self.registry.clone() else {
            return;
        };
        // 用走路时的同一刻，人和脚下的环才不会错开。
        let now = Time::from_ms(i64::try_from(self.now_ms).unwrap_or(i64::MAX));
        let ids = &self.ids;
        self.looks.0.retain(|key, look| {
            let kept = ids.contains_key(key);
            if !kept && look.shown {
                out.gone.push(SpaceId(key.0));
            }
            kept
        });
        for (&key, &id) in &self.ids {
            let (Some(space), Some(pose)) = (self.spaces.get_mut(key), self.rig.pose(id, now))
            else {
                continue;
            };
            let shape = ring_shape_of(space);
            let changes = space.take_changes();
            let chunks = changes.iter().map(|c| (key, c.pos.chunk()));
            self.restaged.extend(chunks);
            let look = self.looks.0.entry(key).or_insert_with(|| {
                let cells = space.cells();
                let chunks = cells.iter().map(|(p, _)| (key, p.chunk()));
                self.restaged.extend(chunks);
                Look {
                    progress: begin(shape, cells, registry.clone()),
                    shown: false,
                    level: 0,
                }
            });
            if let Progress::Building(done, late) = &mut look.progress {
                late.extend(changes);
                match done.try_recv() {
                    Ok(mut mesher) => {
                        mesher.follow(late, &*registry);
                        look.progress = Progress::Ready(Box::new(mesher));
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => look.progress = Progress::Failed,
                }
            } else if let Progress::Ready(mesher) = &mut look.progress {
                mesher.follow(&changes, &*registry);
            }
            let place = placement(&pose);
            let size = (shape.radius() + shape.rim()) as f32 * 2.0 + shape.deck_width() as f32;
            let far = self.outlook.eye.distance(place.at.as_vec3()) - size / 2.0;
            let owned = self.owners.contains_key(&key);
            let sight = ring_sight(self.outlook.sight, owned);
            let hidden = !detail::seen(far, size, sight);
            look.level = detail::level(far, look.level);
            let update = match &mut look.progress {
                Progress::Ready(mesher) if !hidden => {
                    mesher.step(look.level, PER_FRAME, &*registry, slot)
                }
                _ => Default::default(),
            };
            out.frames.push(SpaceFrame {
                id: SpaceId(key.0),
                place,
                hidden,
                cut: !std::mem::replace(&mut look.shown, true),
                bend: Some(RingBend {
                    radius: shape.radius() as f32,
                    deck_half: (shape.deck_width() / 2.0) as f32,
                    lofty: !owned,
                }),
                meshes: update.meshes,
                removed: update.gone,
            });
        }
    }
}

#[cfg(test)]
mod tests;
