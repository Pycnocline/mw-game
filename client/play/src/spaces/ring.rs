//! 单机里的大环：怎么摆、怎么转，放下、拆掉和传送上去。
mod garden;
mod lab;

pub(super) use lab::VACUUM_TAG;
pub use lab::{RingReadout, RingSpinMode};

use super::look::ring_sight;
use super::SpaceHost;
use crate::game::VoxelGame;
use glam::{DVec3, Vec3};
use mw_forge_ring::pave_shape;
use mw_landmark::detail;
use mw_motion::{Act, Drive, Quat, Seat};
use mw_physics::UniformGravity;
use mw_ring::{PlaceCheck, RingShape};
use mw_space_store::{Space, SpaceKey, Wrap};
use mw_space_walk::{ring_shape_of, Ring};
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 现成的大环摆在玩家北边多远，格。站在原地抬头看得见整座。
const AHEAD: f64 = 130.0;
/// 环底离玩家脚底的高度，格。
const CLEARANCE: f64 = 38.0;
/// 斜着朝向玩家：既看得见里外两面，太阳也照得进内侧。轴朝正北时环顶会一直挡着内侧。
const SLANT: f64 = std::f64::consts::FRAC_PI_4;
/// 表皮三层，从最上面一层起。
const SKIN: [&str; 3] = ["base:grass", "base:dirt", "base:stone"];

/// 按实际环尺寸与普通世界统一地表重力计算默认额定周期（秒）。
pub(super) fn rated_lap_seconds(shape: RingShape) -> f64 {
    shape.rated_period(UniformGravity::overworld().magnitude())
}

/// 远程环解包使用的尺寸：熔星炉外环保持旧版 480×80，其余沿用已有或标准轨道大环尺寸。
pub(super) fn remote_ring_wrap(host: &SpaceHost, key: SpaceKey) -> Option<Wrap> {
    let shape = if host.owners.contains_key(&key) {
        RingShape::legacy()
    } else {
        host.spaces
            .get(key)
            .map_or_else(RingShape::standard, ring_shape_of)
    };
    Wrap::new(shape.along(), shape.around())
}

/// 校验能否在大环指定格放置新方块，超限时返回本环限高提示。
pub(super) fn check_ring_place(space: &Space, at: BlockPos) -> Result<(), Option<String>> {
    let shape = ring_shape_of(space);
    match shape.check_place(mw_ring::Cell {
        u: at.x,
        h: at.y,
        s: at.z,
    }) {
        PlaceCheck::Allowed => Ok(()),
        PlaceCheck::NotBuildable => Err(None),
        PlaceCheck::OverHeight { max_height } => Err(Some(crate::i18n::tr_args(
            "play.ring.over_height",
            &[("max", &max_height.to_string())],
        ))),
    }
}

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

impl SpaceHost {
    pub(super) fn attach(&mut self, key: SpaceKey, ring: Ring) -> Result<(), String> {
        let id = self
            .rig
            .add(None, ring.seat, Act::Spin(Ring::AXIS), ring.drive);
        self.ids.insert(key, id.map_err(|e| e.to_string())?);
        self.rings.insert(key, ring);
        Ok(())
    }

    /// 将当前维度全部大环构造为载具求解器使用的内甲板描述（无远程引力，仅内壁接触带有效）。
    pub(super) fn ring_decks(&self, now_ms: u64) -> Vec<mw_fleet::RingDeck> {
        let now = mw_motion::Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
        let stone = mw_physics::MaterialId("base:stone".to_owned());
        let mat = mw_player::PlayerConfig::default().surface_material(&stone);
        self.ids
            .iter()
            .filter_map(|(&key, &id)| {
                let space = self.spaces.get(key)?;
                let shape = ring_shape_of(space);
                let pose = self.rig.pose(id, now)?;
                Some(mw_fleet::RingDeck {
                    pose,
                    inner_radius: shape.inner_deck_radius(),
                    half_width: shape.deck_width() * 0.5,
                    shell_thickness: shape.rim() * 2.0,
                    material_id: stone.clone(),
                    material: mat,
                    overrides: Vec::new(),
                })
            })
            .collect()
    }

    /// 放下一座新的大环（标准轨道大环尺寸）。
    pub(super) fn build(&mut self, plan: &RingPlan, now_ms: i64) -> Result<SpaceKey, String> {
        self.build_with(RingShape::standard(), plan, now_ms)
    }

    /// 按指定尺寸放下一座新的大环。
    pub(super) fn build_with(
        &mut self,
        shape: RingShape,
        plan: &RingPlan,
        now_ms: i64,
    ) -> Result<SpaceKey, String> {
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
        self.raise_shape(shape, ring, |space| {
            pave_shape(space, shape, plan.skin);
            Ok(())
        })
    }

    /// 放下一座熔星炉大环，方块由 `fill` 铺。铺不成就当没放过。
    #[cfg_attr(not(feature = "factory"), allow(dead_code))]
    pub(super) fn raise(
        &mut self,
        ring: Ring,
        fill: impl FnOnce(&mut Space) -> Result<(), String>,
    ) -> Result<SpaceKey, String> {
        self.raise_shape(RingShape::legacy(), ring, fill)
    }

    /// 按指定环尺寸放下一座大环，方块由 `fill` 铺。铺不成就当没放过。
    pub(super) fn raise_shape(
        &mut self,
        shape: RingShape,
        ring: Ring,
        fill: impl FnOnce(&mut Space) -> Result<(), String>,
    ) -> Result<SpaceKey, String> {
        let wrap = Wrap::new(shape.along(), shape.around()).ok_or("大环的尺寸不能首尾相接")?;
        let key = self.spaces.create(Some(wrap));
        let space = self.spaces.get_mut(key).ok_or("新建的空间不见了")?;
        let done = fill(space);
        // 画面从头抄一遍，不用逐格补。
        space.take_changes();
        if let Err(e) = done.and_then(|()| self.attach(key, ring)) {
            self.spaces.remove(key);
            return Err(e);
        }
        Ok(key)
    }

    /// 拆掉一座大环。站在上面的人下一帧留在主世界的原处。
    pub(super) fn remove_ring(&mut self, key: SpaceKey) {
        self.works.touch(key);
        self.spaces.remove(key);
        self.ids.remove(&key);
        self.owners.remove(&key);
        self.vacuum.remove(&key);
        self.extensions.remove(&key);
        self.rings.remove(&key);
        self.strays = true;
    }

    /// 拆掉全部独立的大环，返回拆了几座。熔星炉的环跟着熔星炉走，不在此列。
    pub(super) fn clear_rings(&mut self) -> usize {
        let owned = |k: &&SpaceKey| self.owners.contains_key(k);
        let free: Vec<SpaceKey> = self.rings.keys().filter(|k| !owned(k)).copied().collect();
        free.iter().for_each(|&key| self.remove_ring(key));
        free.len()
    }
}

impl VoxelGame {
    /// 玩家北边一座现成的大环，草皮朝外，慢慢转。
    fn ring_ahead(&self) -> Result<RingPlan, String> {
        let mut skin = [mw_world::AIR; 3];
        for (slot, name) in skin.iter_mut().zip(SKIN) {
            let id = self.registry.lookup(name);
            *slot = id.ok_or_else(|| format!("缺少方块 {name}"))?;
        }
        let shape = RingShape::standard();
        let feet = self.player.body.pos.as_dvec3();
        let rise = shape.radius() + shape.rim() + CLEARANCE;
        Ok(RingPlan {
            center: [feet.x, feet.y + rise, feet.z - AHEAD],
            heading: SLANT,
            lap_seconds: rated_lap_seconds(shape),
            skin,
        })
    }

    /// 在玩家北边放下现成的大环，铺好路、种上树，返回编号。
    pub fn spawn_garden_ring(&mut self) -> Result<SpaceKey, String> {
        let key = self.spawn_ring(&self.ring_ahead()?)?;
        let cells = garden::garden(RingShape::standard(), &*self.registry);
        if let Some(space) = self.dim.spaces.spaces.get_mut(key) {
            for (at, block) in cells {
                space.set(at, block);
            }
            // 画面从头抄一遍，不用逐格补。
            space.take_changes();
        }
        Ok(key)
    }

    /// 在当前维度放下一座能走能挖的大环，返回编号。联机时不支持。
    pub fn spawn_ring(&mut self, plan: &RingPlan) -> Result<SpaceKey, String> {
        if self.remote_life.is_some() {
            return Err("联机时还不能放大环".into());
        }
        let now = i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX);
        self.dim.spaces.build(plan, now)
    }

    /// 拆掉当前维度的全部大环，上面的方块一起消失。返回拆了几座。
    pub fn clear_rings(&mut self) -> usize {
        let gone = self.dim.spaces.clear_rings();
        self.sync_works();
        self.drop_spilled();
        gone
    }

    /// 从 `eye` 看，看得见的大环和巨型建筑画到多远，格；都没有时是 0。画面的远裁剪面至少要到
    /// 这里。雾有多远按最近一次 [`VoxelGame::space_draws`] 算，更远的已经融进天色。
    pub fn giant_reach(&self, eye: Vec3) -> f32 {
        let host = &self.dim.spaces;
        let rings = host.rings.iter().filter_map(|(key, ring)| {
            let space = host.spaces.get(*key)?;
            let shape = ring_shape_of(space);
            let half = (shape.radius() + shape.rim() + shape.deck_width() / 2.0) as f32;
            let far = DVec3::from(ring.seat.at).distance(eye.as_dvec3()) as f32;
            let sight = ring_sight(host.outlook.sight, host.owners.contains_key(key));
            detail::seen(far - half, half * 2.0, sight).then(|| (far + half).min(sight))
        });
        let rings = rings.fold(0.0, f32::max);
        #[cfg(feature = "factory")]
        let rings = rings.max(self.landmark_reach(eye).min(host.outlook.sight));
        rings
    }

    /// 离玩家最近的大环，内侧最低处的落脚点。
    pub fn ring_landing(&self) -> Option<Vec3> {
        let me = self.player.body.pos.as_dvec3();
        let far = |(_, r): &(&SpaceKey, &Ring)| DVec3::from(r.seat.at).distance_squared(me);
        let (&key, near) = self
            .dim
            .spaces
            .rings
            .iter()
            .min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let shape = self
            .dim
            .spaces
            .spaces
            .get(key)
            .map_or_else(RingShape::standard, ring_shape_of);
        // 圆角半径也是半个厚度：内侧地面在中线以内这么远。
        let deck = shape.radius() - shape.rim();
        let at = DVec3::from(near.seat.at) - DVec3::Y * (deck - 1.0);
        Some(at.as_vec3())
    }

    /// 放下一座旧版 480×80 大环（用于兼容性测试与旧档回归）。
    pub fn spawn_legacy_ring(&mut self, plan: &RingPlan) -> Result<SpaceKey, String> {
        if self.remote_life.is_some() {
            return Err("联机时还不能放大环".into());
        }
        let now = i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX);
        self.dim.spaces.build_with(RingShape::legacy(), plan, now)
    }

    /// 指定大环的几何尺寸。
    #[must_use]
    pub fn ring_shape(&self, key: SpaceKey) -> Option<RingShape> {
        if !self.dim.spaces.rings.contains_key(&key) {
            return None;
        }
        Some(ring_shape_of(self.dim.spaces.spaces.get(key)?))
    }
}
