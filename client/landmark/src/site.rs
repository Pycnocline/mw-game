//! 现在有哪些巨型建筑，每座画到哪一档、哪几段。
use crate::mesh::{build, Built};
use crate::{detail, Cells};
use glam::{DVec3, Vec3};
use mw_scene::voxel::{Bounds, ChunkMesh, Placement, SpaceId, CHUNK};
use mw_stream::SlotMap;
use mw_world::{BlockPos, ChunkPos, Registry};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

/// 哪一种建筑、原点在哪。同名同原点就是同一座，不会重建。
pub type Name = (&'static str, BlockPos);

/// 一座这一帧要怎么画。
pub struct Draw {
    /// 渲染器上的编号。
    pub id: SpaceId,
    /// 摆放，一直不变。
    pub place: Placement,
    /// 这一帧不用画。网格留着，再出现时不重传。
    pub hidden: bool,
    /// 新画出来或换了档的段。
    pub meshes: Vec<ChunkMesh>,
    /// 不用再画的段。
    pub removed: Vec<[i32; 3]>,
}

enum Work {
    Building(Receiver<Option<Built>>),
    Ready(Box<Shown>),
    /// 没有方块或建不出来，不画。
    Nothing,
}

struct Shown {
    built: Built,
    bounds: Bounds,
    /// 正在用 `built.levels` 里的第几档。
    level: usize,
    /// 渲染器上有的段。
    parts: BTreeSet<[i32; 3]>,
}

struct Site {
    id: SpaceId,
    work: Work,
}

/// 一个维度里的全部巨型建筑。
pub struct Landmarks {
    registry: Arc<Registry>,
    slots: SlotMap,
    next: u32,
    sites: BTreeMap<Name, Site>,
    gone: Vec<SpaceId>,
}

impl Landmarks {
    /// `first` 起的编号归这里用，宿主别的会动的格子不能占。
    #[must_use]
    pub fn new(registry: Arc<Registry>, slots: SlotMap, first: u32) -> Self {
        Self {
            registry,
            slots,
            next: first,
            sites: BTreeMap::new(),
            gone: Vec::new(),
        }
    }

    /// 让清单和 `wanted` 一致。新来的调一次 `cells`，拿回的闭包在后台线程运行，给出全部方块。
    pub fn follow<F>(&mut self, wanted: &[Name], cells: impl Fn(&Name) -> F)
    where
        F: FnOnce(&Registry) -> Cells + Send + 'static,
    {
        let gone = &mut self.gone;
        self.sites.retain(|name, site| {
            let kept = wanted.contains(name);
            if !kept {
                gone.push(site.id);
            }
            kept
        });
        for name in wanted {
            if self.sites.contains_key(name) {
                continue;
            }
            let work = begin(cells(name), self.registry.clone(), self.slots.clone());
            let id = SpaceId(self.next);
            self.next += 1;
            self.sites.insert(*name, Site { id, work });
        }
    }

    /// 渲染器丢掉了全部网格，例如换了维度。返回要撤下的编号；下一帧重发，不重建。
    pub fn withdraw(&mut self) -> Vec<SpaceId> {
        let mut out = std::mem::take(&mut self.gone);
        for site in self.sites.values_mut() {
            if let Work::Ready(shown) = &mut site.work {
                shown.parts.clear();
            }
            out.push(site.id);
        }
        out
    }

    /// 已经拆掉、要从渲染器撤下的。取走后清空。
    pub fn take_gone(&mut self) -> Vec<SpaceId> {
        std::mem::take(&mut self.gone)
    }

    /// 从 `eye` 看，看得见的里面最远处有多远，格；一座也没有时是 0。远裁剪面至少要到这里。
    #[must_use]
    pub fn reach(&self, eye: Vec3, sight: f32) -> f32 {
        let far = self.sites.values().filter_map(|s| match &s.work {
            Work::Ready(shown) => Some(&shown.bounds),
            _ => None,
        });
        far.filter(|b| detail::seen(b.distance(eye), b.radius() * 2., sight))
            .map(|b| b.centre().distance(eye) + b.radius())
            .fold(0., f32::max)
    }

    /// 这一帧怎么画。雾在 `sight` 格处满；`drawn` 回答一个世界区块是不是已经由真方块画着。
    pub fn frame(&mut self, eye: Vec3, sight: f32, drawn: impl Fn(ChunkPos) -> bool) -> Vec<Draw> {
        let sites = self.sites.values_mut();
        sites
            .filter_map(|site| {
                site.receive();
                let Work::Ready(shown) = &mut site.work else {
                    return None;
                };
                Some(shown.draw(site.id, eye, sight, &drawn))
            })
            .collect()
    }
}

fn begin<F>(cells: F, registry: Arc<Registry>, slots: SlotMap) -> Work
where
    F: FnOnce(&Registry) -> Cells + Send + 'static,
{
    let (send, done) = sync_channel(1);
    // 发不出去说明这座已经拆了或这局已经关了，没人要结果。
    let job = move || drop(send.send(build(&cells(&registry), &*registry, &slots)));
    let thread = std::thread::Builder::new().name("landmark-mesh".into());
    match thread.spawn(job) {
        Ok(_) => Work::Building(done),
        Err(e) => {
            eprintln!("建远景轮廓的线程起不来：{e}");
            Work::Nothing
        }
    }
}

impl Site {
    fn receive(&mut self) {
        let Work::Building(done) = &self.work else {
            return;
        };
        self.work = match done.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(Some(built)) => {
                Shown::new(built).map_or(Work::Nothing, |s| Work::Ready(Box::new(s)))
            }
            Ok(None) | Err(TryRecvError::Disconnected) => Work::Nothing,
        };
    }
}

impl Shown {
    fn new(built: Built) -> Option<Self> {
        let keys = built.levels.iter().flat_map(|l| l.keys());
        let own = Bounds::of_chunks(keys)?;
        let base = corner(built.base).as_vec3();
        Some(Self {
            bounds: Bounds {
                min: own.min + base,
                max: own.max + base,
            },
            built,
            level: 0,
            parts: BTreeSet::new(),
        })
    }

    fn draw(
        &mut self,
        id: SpaceId,
        eye: Vec3,
        sight: f32,
        drawn: &impl Fn(ChunkPos) -> bool,
    ) -> Draw {
        let base = self.built.base;
        let mut out = Draw {
            id,
            place: Placement {
                at: corner(base),
                turn: glam::DQuat::IDENTITY,
            },
            hidden: false,
            meshes: Vec::new(),
            removed: Vec::new(),
        };
        let distance = self.bounds.distance(eye);
        if !detail::seen(distance, self.bounds.radius() * 2., sight) {
            out.hidden = true;
            return out;
        }
        // 真方块由细到粗是另一套；这里最细也是第二档。
        let level = detail::level(distance, self.level + 1).max(1) - 1;
        let swapped = level != self.level;
        self.level = level;
        let parts = &self.built.levels[level];
        let open =
            |k: &[i32; 3]| !drawn(ChunkPos::new(base.x + k[0], base.y + k[1], base.z + k[2]));
        self.parts.retain(|k| {
            let kept = parts.contains_key(k) && open(k);
            if !kept {
                out.removed.push(*k);
            }
            kept
        });
        for (k, mesh) in parts {
            let have = self.parts.contains(k);
            if (!have || swapped) && open(k) {
                self.parts.insert(*k);
                out.meshes.push(mesh.clone());
            }
        }
        out.hidden = self.parts.is_empty();
        out
    }
}

fn corner(c: ChunkPos) -> DVec3 {
    DVec3::new(c.x.into(), c.y.into(), c.z.into()) * f64::from(CHUNK)
}
