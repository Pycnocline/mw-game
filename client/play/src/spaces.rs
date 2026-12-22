//! 附着空间的接线：保管大环，按游戏时间算出它转到哪，让玩家走上去、在上面挖放。
//!
//! 规则在 `mw-space-walk`，方块存放在 `mw-space-store`，姿态在 `mw-motion`。玩家在空间里时，
//! 走路用格子坐标；一帧的其余部分（区块流、拾取、界面）看到的是换回主世界的坐标。
//!
//! 载具也在这里，见 `fleet`：单机的姿态由 `mw-fleet` 的物理给出，联机的由服务端给。联机的大环见 `remote`。

mod aim;
mod draw;
mod edit;
mod fleet;
#[cfg(feature = "factory")]
mod forge;
#[cfg(feature = "factory")]
mod landmark;
mod look;
mod machines;
mod remote;
mod ring;
#[cfg(feature = "factory")]
mod rotors;
mod shell;
mod stance;
mod walk;

pub use aim::SpaceAim;
pub use draw::{SpaceDraws, SpaceFrame};
pub(crate) use fleet::DeckFeet;
pub use fleet::{preset::PRESETS, DeckPose};
pub use remote::RemoteDecks;
pub use ring::{RingPlan, RingReadout, RingSpinMode};
pub use stance::Stance;
pub(crate) use walk::Loaded;

use crate::game::VoxelGame;
use crate::saving::Saving;
use mw_motion::{Quat, Rig, SpaceId, Time};
use mw_player::Carried;
use mw_ring::RingShape;
use mw_save::StateStore;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SaveLedger, SpaceKey, Spaces};
use mw_space_walk::{decode_ring, encode_ring, Footing, Nearby, Rider, Ring};
use mw_world::{BlockId, BlockPos, ChunkPos, Registry};
use ring::placed_at_rest;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 跳离载具甲板这么高以内还算在车上，格。跳起来时不会被甩在后面。
const DECK: f64 = 3.0;

/// 玩家在空间里时的两份坐标。
#[derive(Clone, Copy, Debug)]
struct Stash {
    /// 格子坐标。
    inner: Carried,
    /// 上一帧交给其余部分的主世界坐标。读档后的第一帧还没有。
    shown: Option<Carried>,
}

/// 画面从哪里看、看得到多远，每帧由渲染那一侧给出。
#[derive(Clone, Copy, Debug, Default)]
struct Outlook {
    eye: glam::Vec3,
    /// 雾在这么远处满，格。
    sight: f32,
}

/// 一个维度里的全部附着空间，以及玩家在哪个上面。
#[derive(Default)]
pub(crate) struct SpaceHost {
    spaces: Spaces,
    ledger: SaveLedger,
    registry: Option<Arc<Registry>>,
    rings: BTreeMap<SpaceKey, Ring>,
    rig: Rig,
    ids: BTreeMap<SpaceKey, SpaceId>,
    /// 属于某座熔星炉的大环。
    owners: BTreeMap<SpaceKey, mw_forge_ring::Owner>,
    /// 控制器拆掉了、还没收走的大环。
    orphans: mw_forge_ring::Orphans,
    /// 上次核对时工厂结构的变化次数，没变就不用再核对。
    #[cfg(feature = "factory")]
    structures_seen: Option<u64>,
    /// 服务端说有的东西，只有远程局才有。
    told: Option<remote::Told>,
    /// 车队。
    yard: Option<fleet::Yard>,
    painter: draw::Painter,
    outlook: Outlook,
    /// 本维度里建好的双塔天桥，各自的建造原点。
    towers: Vec<BlockPos>,
    /// 第一座巨型建筑出现时才建。
    #[cfg(feature = "factory")]
    landmarks: Option<mw_landmark::Landmarks>,
    looks: look::Looks,
    /// 方块变过、有造型的机器要重数的区块。
    restaged: BTreeSet<(SpaceKey, ChunkPos)>,
    /// 这一帧走路时的游戏时间，毫秒。
    now_ms: u64,
    #[cfg(feature = "factory")]
    rotors: rotors::Rotors,
    rider: Rider,
    stash: Option<Stash>,
    /// 玩家在飞。熔星炉的环对步行的人踩上才算，免得在登环的楼梯上一跳就被吸走。
    flying: bool,
    /// 这一帧瞄准的格子。
    target: Option<aim::Target>,
    /// 这一帧右键打开的载具窗口。
    opened: Option<fleet::Opened>,
    /// 可能有方块已经没了、东西还没还给玩家的口袋。
    strays: bool,
    /// 这一帧的镜头。
    view: Option<([f64; 3], Quat)>,
    /// 自己的身体怎么站，第三人称、影子和倒影用。
    footing: Footing,
    stance: Option<stance::Stance>,
}

impl SpaceHost {
    /// 读本维度的附着空间，没存过就是空的。读不出时拒绝开档，免得下次保存把它覆盖掉。
    pub(crate) fn open(
        registry: &Arc<Registry>,
        saving: Option<&Saving>,
        slots: mw_stream::SlotMap,
    ) -> Result<Self, String> {
        let mut host = Self {
            registry: Some(registry.clone()),
            yard: Some(fleet::Yard::open(registry)?),
            painter: draw::Painter::new(slots),
            strays: true,
            ..Self::default()
        };
        let Some(saving) = saving else {
            return Ok(host);
        };
        host.towers = saving.with_store(|store| crate::sky_towers::open(store))?;
        let read = saving.with_store(|store| Spaces::load(store, registry.as_ref()));
        let (spaces, ledger, missing) = read.map_err(|e| format!("存档里的附着空间读不出：{e}"))?;
        if !missing.is_empty() {
            eprintln!(
                "附着空间里有不认识的方块，按空气读取：{}",
                missing.join("、")
            );
        }
        let yard = host.yard.as_mut().ok_or("车队没有建好")?;
        if let Some(key) = yard.restore(&spaces).first() {
            return Err(format!("存档里 {} 号载具的状态读不出", key.0));
        }
        let vehicles: Vec<SpaceKey> = yard.fleet.keys().collect();
        for (key, space) in spaces.iter().filter(|(k, _)| !vehicles.contains(k)) {
            let (ring, inside) = decode_ring(space.note())
                .ok_or_else(|| format!("存档里 {} 号附着空间的姿态读不出", key.0))?;
            host.attach(key, ring)?;
            if let Some(owner) = mw_forge_ring::decode_owner(space.note()) {
                host.owners.insert(key, owner);
            }
            if let Some(inner) = inside {
                host.stash = Some(Stash { inner, shown: None });
                host.rider = Rider::inside(key, placed_at_rest(ring));
            }
        }
        (host.spaces, host.ledger) = (spaces, ledger);
        Ok(host)
    }

    /// 写本维度的附着空间。
    pub(crate) fn save(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(registry) = self.registry.clone() else {
            return Ok(());
        };
        crate::sky_towers::save(&self.towers, store)?;
        if let Some(yard) = &self.yard {
            yard.fleet.write_notes(&mut self.spaces);
        }
        let current = self.rider.current();
        for (&key, ring) in &self.rings {
            let inside = self.stash.filter(|_| current == Some(key));
            if let Some(space) = self.spaces.get_mut(key) {
                let mut note = encode_ring(ring, inside.map(|s| s.inner).as_ref());
                if let Some(owner) = self.owners.get(&key) {
                    note.extend(mw_forge_ring::encode_owner(*owner));
                }
                space.set_note(note);
            }
        }
        self.spaces
            .save(store, &mut self.ledger, registry.as_ref())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// 全部空间在某一刻的样子。
    fn nearby(&self, now_ms: u64) -> Vec<Nearby<'_>> {
        let now = Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
        let rings = self.ids.iter().filter_map(|(&key, &id)| {
            Some(Nearby {
                key,
                space: self.spaces.get(key)?,
                placed: Placed {
                    grid: Grid::Ring(RingShape::standard()),
                    pose: self.rig.pose(id, now)?,
                },
                hold: if self.flying || !self.owners.contains_key(&key) {
                    Ring::HOLD
                } else {
                    Hold::Touch {
                        leave: mw_ring::FIELD_LEAVE,
                    }
                },
                priority: 0,
            })
        });
        let fleet = self.yard.as_ref().map(|y| &y.fleet);
        let vehicles = fleet.into_iter().flat_map(|f| {
            f.keys().filter_map(|key| {
                Some(Nearby {
                    key,
                    space: self.spaces.get(key)?,
                    placed: Placed {
                        grid: Grid::Straight,
                        pose: f.shown(key)?,
                    },
                    hold: Hold::Touch { leave: DECK },
                    priority: 1,
                })
            })
        });
        let all = rings.chain(vehicles);
        #[cfg(feature = "factory")]
        let all = all.chain(self.rotors.nearby());
        all.collect()
    }

    /// 这个维度里一个附着空间也没有，玩家也不在哪个上面。
    fn quiet(&self) -> bool {
        let parked = self.yard.as_ref().is_none_or(|y| y.fleet.is_empty());
        #[cfg(feature = "factory")]
        let parked = parked && self.rotors.is_empty();
        self.ids.is_empty() && parked && self.stash.is_none() && self.rider.current().is_none()
    }
}

impl VoxelGame {
    /// 玩家脚下的附着空间，以及在它格子里的脚底位置。
    pub fn on_space(&self) -> Option<(SpaceKey, glam::Vec3)> {
        let host = &self.dim.spaces;
        Some((host.rider.current()?, host.stash?.inner.pos))
    }

    /// 附着空间里一格的方块。
    pub fn space_block(&self, key: SpaceKey, p: BlockPos) -> Option<BlockId> {
        Some(self.dim.spaces.spaces.get(key)?.get(p))
    }
}
