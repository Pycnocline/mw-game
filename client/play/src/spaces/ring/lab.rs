//! 单机旋转居住舱试验场景：静止、正转、反转、平滑变速与失重区返回入口。
//!
//! 仅布置场景、材质跑道、落点标记与初态，不切换任何物理规则。
use super::{RingPlan, SpaceHost, AHEAD, CLEARANCE, SKIN};
use crate::game::VoxelGame;
use glam::Vec3;
use mw_motion::Time;
use mw_player::Carried;
use mw_ring::RingShape;
use mw_space_store::SpaceKey;
use mw_space_walk::{ring_shape_of, Ring, SurfaceConstraint};
use mw_world::{BlockPos, BlockRegistry};

/// 显式真空/轨道大环在附加数据扩展行里的持久化标记。
pub(in crate::spaces) const VACUUM_TAG: &str = "ring_gravity vacuum";

impl SpaceHost {
    /// 指定大环所处的外层重力加速度：显式真空/轨道环为零，主世界环取传入的地表重力。
    pub(in crate::spaces) fn ring_external_gravity(
        &self,
        key: SpaceKey,
        overworld_g: f64,
    ) -> [f64; 3] {
        if self.vacuum.contains(&key) {
            [0.0; 3]
        } else {
            [0.0, -overworld_g, 0.0]
        }
    }
}

/// 可重复进入的旋转居住舱试验转速预设（只布置初态，不切换物理规则）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RingSpinMode {
    /// 静止（无转速、零离心载荷）。
    Rest,
    /// 正向旋转，给定周期（秒）。
    Forward {
        /// 旋转一周的秒数（须为正有限值）。
        lap_seconds: f64,
    },
    /// 反向旋转，给定周期（秒）。
    Reverse {
        /// 旋转一周的秒数（须为正有限值）。
        lap_seconds: f64,
    },
}

impl RingSpinMode {
    /// 换算为有符号周期（秒）；`0.0` 表示静止。
    #[must_use]
    pub fn signed_lap_seconds(self) -> f64 {
        match self {
            Self::Rest => 0.0,
            Self::Forward { lap_seconds } => lap_seconds.abs(),
            Self::Reverse { lap_seconds } => -lap_seconds.abs(),
        }
    }
}

/// 旋转居住舱实时状态读数（供试验场景与玩家界面核对）。
#[derive(Clone, Debug, PartialEq)]
pub struct RingReadout {
    /// 空间编号。
    pub key: SpaceKey,
    /// 玩家是否位于居住舱体积内。
    pub in_volume: bool,
    /// 脚底是否几何接触表面。
    pub feet_touching: bool,
    /// 法向支持载荷除以质量（格/秒²）。
    pub normal_load_per_mass: f64,
    /// 当前角速度（绕环轴，rad/s）。
    pub spin_rad_s: f64,
    /// 当前角加速度（绕环轴，rad/s²）。
    pub spin_accel_rad_s2: f64,
    /// 脚下材质标识。
    pub surface_material: String,
    /// 是否处于显式附着约束（磁力靴/安全绳）下。
    pub constrained: bool,
    /// 入口/落点标记沿环坐标 `u`。
    pub marker_u: f64,
}

impl VoxelGame {
    /// 在当前维度布置一座可重复进入的单机旋转居住舱试验环（含石质跑道、冰面滑道与落点标记）。
    ///
    /// 仅布置场景与初态，不切换任何物理规则。返回 `(环编号, 内甲板入口世界坐标)`。
    pub fn spawn_habitat_test_ring(
        &mut self,
        mode: RingSpinMode,
    ) -> Result<(SpaceKey, Vec3), String> {
        let mut skin = [mw_world::AIR; 3];
        for (slot, name) in skin.iter_mut().zip(SKIN) {
            *slot = self
                .registry
                .lookup(name)
                .ok_or_else(|| format!("缺少方块 {name}"))?;
        }
        let shape = RingShape::standard();
        let feet = self.player.body.pos;
        let rise = shape.radius() + shape.rim() + CLEARANCE;
        let plan = RingPlan {
            center: [feet.x, feet.y + rise, feet.z - AHEAD],
            heading: 0.0,
            lap_seconds: mode.signed_lap_seconds(),
            skin,
        };
        let key = self.spawn_ring(&plan)?;
        self.set_ring_vacuum(key, true)?;
        let ice = self.registry.lookup("base:ice");
        let stone = self.registry.lookup("base:stone");
        if let Some(space) = self.dim.spaces.spaces.get_mut(key) {
            if let Some(id) = ice {
                for u in 10..26 {
                    space.set(BlockPos::new(u, -1, 14), id);
                }
            }
            if let Some(id) = stone {
                for u in 0..8 {
                    space.set(BlockPos::new(u, -1, 10), id);
                }
                // 入口落点标记柱（位于步道旁侧，便于观察科里奥利偏移）。
                space.set(BlockPos::new(0, 0, 12), id);
            }
            space.take_changes();
        }
        let entrance = self.ring_entrance_world(key).ok_or("试验环姿态不可用")?;
        Ok((key, entrance))
    }

    /// 平滑调整大环转速（支持静止、正转、反转和平滑变速），不制造瞬时跳变。
    pub fn set_ring_spin(
        &mut self,
        key: SpaceKey,
        mode: RingSpinMode,
        over_ms: u32,
    ) -> Result<(), String> {
        let ring = self
            .dim
            .spaces
            .rings
            .get(&key)
            .copied()
            .ok_or("找不到指定大环")?;
        let now_ms = i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX);
        let lap = mode.signed_lap_seconds();
        let target_rev_s = if lap == 0.0 { 0.0 } else { 1.0 / lap };
        let next = Ring {
            drive: ring.drive.retarget(now_ms, target_rev_s, over_ms),
            ..ring
        };
        self.dim.spaces.attach(key, next)
    }

    /// 设置或清除指定大环的真空/轨道环境标记（外部重力为零）；主世界环默认承受行星重力。
    pub fn set_ring_vacuum(&mut self, key: SpaceKey, vacuum: bool) -> Result<(), String> {
        if !self.dim.spaces.rings.contains_key(&key) {
            return Err("找不到指定大环".into());
        }
        if vacuum && self.dim.spaces.owners.contains_key(&key) {
            return Err("熔星炉维修环位于主世界重力场内，不能设为真空".into());
        }
        if vacuum {
            self.dim.spaces.vacuum.insert(key);
        } else {
            self.dim.spaces.vacuum.remove(&key);
        }
        if self.dim.spaces.rider.current() == Some(key) {
            let ext_g = self
                .dim
                .spaces
                .ring_external_gravity(key, f64::from(self.player.cfg.gravity));
            self.dim.spaces.rider.set_external_gravity(ext_g);
        }
        Ok(())
    }

    /// 指定大环是否显式声明为真空/轨道环境（外部重力为零）。
    #[must_use]
    pub fn is_ring_vacuum(&self, key: SpaceKey) -> bool {
        self.dim.spaces.vacuum.contains(&key)
    }

    /// 设置或移除玩家在独立大环上的显式附着约束（例如磁力靴开关）。
    pub fn set_ring_constraint(&mut self, constraint: Option<SurfaceConstraint>) {
        self.dim.spaces.rider.set_constraint(constraint);
    }

    /// 当前独立大环附着约束。
    #[must_use]
    pub fn ring_constraint(&self) -> Option<SurfaceConstraint> {
        self.dim.spaces.rider.constraint()
    }

    /// 从失重区或任意位置把玩家送回指定大环内甲板入口（共转、清掉路径历史）。
    pub fn return_to_ring_entrance(&mut self, key: SpaceKey) -> Result<(), String> {
        let ring = self
            .dim
            .spaces
            .rings
            .get(&key)
            .copied()
            .ok_or("找不到指定大环")?;
        let shape = self
            .dim
            .spaces
            .spaces
            .get(key)
            .map_or_else(RingShape::standard, ring_shape_of);
        let now = Time::from_ms(i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX));
        let placed = ring.placed_for(shape, now).ok_or("大环姿态不可用")?;
        let pos = glam::DVec3::new(0.5, 0.0, 10.5);
        let carried = Carried {
            pos,
            previous: pos,
            vel: Vec3::ZERO,
            look: self.player.look,
        };
        self.player.carry(carried);
        self.player.body.on_ground = false;
        self.player.body.contact = None;
        self.dim.spaces.rider = mw_space_walk::Rider::inside(key, placed);
        self.dim.spaces.rider.forget_path();
        self.dim.spaces.stash = Some(crate::spaces::Stash {
            inner: carried,
            shown: None,
            on_ground: false,
            crouching: false,
        });
        Ok(())
    }

    /// 读取指定大环的实时受力、转速、脚下材质与落点标记状态。
    #[must_use]
    pub fn ring_readout(&self, key: SpaceKey) -> Option<RingReadout> {
        let ring = self.dim.spaces.rings.get(&key)?;
        let space = self.dim.spaces.spaces.get(key)?;
        let shape = ring_shape_of(space);
        let now = Time::from_ms(i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX));
        let ext_g = self
            .dim
            .spaces
            .ring_external_gravity(key, f64::from(self.player.cfg.gravity));
        let (_placed, sample) = ring.frame_sample_for(shape, now, ext_g)?;
        let contact = self.dim.spaces.rider.contact();
        let on_this = self.dim.spaces.rider.current() == Some(key);
        let mat = if on_this {
            let feet = self
                .dim
                .spaces
                .stash
                .map_or(self.player.body.pos, |s| s.inner.pos);
            let under = (feet - glam::DVec3::Y * 0.05).floor().as_ivec3();
            let space = self.dim.spaces.spaces.get(key)?;
            let id = space.get(BlockPos::new(under.x, under.y, under.z));
            self.registry
                .def(id)
                .map_or_else(|| "base:plain".to_owned(), |d| d.name.clone())
        } else {
            "none".to_owned()
        };
        Some(RingReadout {
            key,
            in_volume: on_this && contact.in_volume,
            feet_touching: on_this && contact.feet_touching,
            normal_load_per_mass: if on_this {
                contact.normal_load_per_mass
            } else {
                0.0
            },
            spin_rad_s: sample.spin_local[2],
            spin_accel_rad_s2: sample.spin_accel_local[2],
            surface_material: mat,
            constrained: on_this && contact.constrained,
            marker_u: 0.5,
        })
    }

    fn ring_entrance_world(&self, key: SpaceKey) -> Option<Vec3> {
        let ring = self.dim.spaces.rings.get(&key)?;
        let shape = ring_shape_of(self.dim.spaces.spaces.get(key)?);
        let now = Time::from_ms(i64::try_from(self.dim.simulation.now_ms()).unwrap_or(i64::MAX));
        let placed = ring.placed_for(shape, now)?;
        let p = placed.point_out([0.5, 0.0, 10.5]);
        Some(Vec3::from(p.map(|v| v as f32)))
    }
}
