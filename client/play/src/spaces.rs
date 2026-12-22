//! 附着空间的单机接线：保管大环，按游戏时间算出它转到哪，让玩家走上去、在上面挖放。
//!
//! 规则在 `mw-space-walk`，方块存放在 `mw-space-store`，姿态在 `mw-motion`。玩家在空间里时，
//! 走路用格子坐标；一帧的其余部分（区块流、拾取、界面）看到的是换回主世界的坐标。
//!
//! 载具也在这里，见 `fleet`：单机的姿态由 `mw-fleet` 的物理给出，联机的由服务端给。大环还只有单机有。

mod draw;
mod edit;
mod fleet;
#[cfg(feature = "factory")]
mod rotors;
mod walk;

pub use draw::{SpaceDraws, SpaceFrame};
pub use fleet::{preset::PRESETS, DeckPose};

use crate::game::VoxelGame;
use crate::saving::Saving;
use mw_motion::{Act, Drive, Pose, Quat, Rig, Seat, SpaceId, Time};
use mw_player::Carried;
use mw_ring::RingShape;
use mw_save::StateStore;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SaveLedger, SpaceKey, Spaces, Wrap};
use mw_space_walk::{decode_ring, encode_ring, Nearby, Rider, Ring};
use mw_world::{BlockId, BlockPos, Registry};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 跳离载具甲板这么高以内还算在车上，格。跳起来时不会被甩在后面。
const DECK: f64 = 3.0;

/// 要放下的大环。
#[derive(Clone, Copy, Debug)]
pub struct RingPlan {
    /// 环心在世界里的位置。
    pub center: [f64; 3],
    /// 环轴的朝向，绕竖直轴转多少弧度。0 时轴朝 z。
    pub heading: f64,
    /// 转一圈多少秒，负数反着转，0 为不转。
    pub lap_seconds: f64,
    /// 表皮三层的方块，从最上面一层起。
    pub skin: [BlockId; 3],
}

/// 玩家在空间里时的两份坐标。
#[derive(Clone, Copy, Debug)]
struct Stash {
    /// 格子坐标。
    inner: Carried,
    /// 上一帧交给其余部分的主世界坐标。读档后的第一帧还没有。
    shown: Option<Carried>,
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
    /// 车队。
    yard: Option<fleet::Yard>,
    painter: draw::Painter,
    #[cfg(feature = "factory")]
    rotors: rotors::Rotors,
    rider: Rider,
    stash: Option<Stash>,
    /// 这一帧右键打开的载具窗口。
    opened: Option<fleet::Opened>,
    /// 可能有方块已经没了、东西还没还给玩家的口袋。
    strays: bool,
    /// 这一帧的镜头。
    view: Option<([f64; 3], Quat)>,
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
        if let Some(yard) = &self.yard {
            yard.fleet.write_notes(&mut self.spaces);
        }
        let current = self.rider.current();
        for (&key, ring) in &self.rings {
            let inside = self.stash.filter(|_| current == Some(key));
            if let Some(space) = self.spaces.get_mut(key) {
                space.set_note(encode_ring(ring, inside.map(|s| s.inner).as_ref()));
            }
        }
        self.spaces
            .save(store, &mut self.ledger, registry.as_ref())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn attach(&mut self, key: SpaceKey, ring: Ring) -> Result<(), String> {
        let id = self
            .rig
            .add(None, ring.seat, Act::Spin(Ring::AXIS), ring.drive);
        self.ids.insert(key, id.map_err(|e| e.to_string())?);
        self.rings.insert(key, ring);
        Ok(())
    }

    /// 放下一座新的大环。
    fn build(&mut self, plan: &RingPlan, now_ms: i64) -> Result<SpaceKey, String> {
        let shape = RingShape::standard();
        let rate = if plan.lap_seconds == 0.0 {
            0.0
        } else {
            1.0 / plan.lap_seconds
        };
        let ring = Ring {
            seat: Seat {
                at: plan.center,
                turn: Quat::about([0.0, 1.0, 0.0], plan.heading),
            },
            drive: Drive::steady(now_ms, 0.0, rate),
        };
        let (along, around) = (shape.along(), shape.around());
        let wrap = Wrap::new(along, around).ok_or("大环的尺寸不能首尾相接")?;
        let key = self.spaces.create(Some(wrap));
        if let Err(e) = self.attach(key, ring) {
            self.spaces.remove(key);
            return Err(e);
        }
        let space = self.spaces.get_mut(key).ok_or("新建的空间不见了")?;
        for (depth, block) in (1..).zip(plan.skin) {
            for u in 0..along as i32 {
                for s in 0..around as i32 {
                    space.set(BlockPos::new(u, -depth, s), block);
                }
            }
        }
        space.take_changes();
        Ok(key)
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
                hold: Ring::HOLD,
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

/// 读档时先按零时刻摆放，第一帧就会换成当时的姿态。
fn placed_at_rest(ring: Ring) -> Placed {
    Placed {
        grid: Grid::Ring(RingShape::standard()),
        pose: Pose {
            at: ring.seat.at,
            turn: ring.seat.turn,
            ..Pose::REST
        },
    }
}

impl VoxelGame {
    /// 在当前维度放下一座能走能挖的大环，返回编号。联机时不支持。
    pub fn spawn_ring(&mut self, plan: &RingPlan) -> Result<SpaceKey, String> {
        if self.remote_life.is_some() {
            return Err("联机时还不能放大环".into());
        }
        let now = i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX);
        self.dim.spaces.build(plan, now)
    }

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
