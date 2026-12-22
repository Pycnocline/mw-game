//! 直格舱（飞机、载具、无重力飞船试验舱）内乘员的惯性与接触规则。
//!
//! 将坐席约束与甲板库仑摩擦严格分开：
//! - 坐席乘员（[`OccupantMode::Seated`]）受显式刚性座位约束锁定在座位点，不随舱体加减速或转弯滑动；
//! - 未固定乘员（[`OccupantMode::Deck`]）复用 `mw-physics` 的随体系加速度与无状态库仑接触求解器，
//!   在加速、刹车、转弯、停推和自由落体下保留真实惯性；
//! - 离座、起跳和换空间只通过 `Pose::surface_velocity` / `mw_physics::{enter_frame, leave_frame}`
//!   换算一次速度，不跨传送、断开或卸载做差分。
use mw_physics::contact::{
    normal_load_from_accel, resolve_material_pair, solve_contact, ContactInput,
};
use mw_physics::{
    enter_frame, frame_accel, leave_frame, ContactResult, ContactState, FrameSample, MaterialDef,
    MaterialId, MaterialPairOverride, PhysicsError,
};
use mw_space::{Mover, Placed};

/// 直格舱乘员约束模式。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OccupantMode {
    /// 坐在驾驶位或乘客座上，受刚性坐席约束锁定于 `seat_local`。
    Seated {
        /// 座位在舱体格子坐标中的位置。
        seat_local: [f64; 3],
    },
    /// 未固定，站在或漂浮在舱内，受参考系惯性项与甲板摩擦约束。
    Deck,
}

/// 直格舱甲板表面属性。
#[derive(Clone, Debug, PartialEq)]
pub struct CabinDeck {
    /// 指向乘员受力侧的甲板法线（随体轴，不必预归一化）。
    pub normal_local: [f32; 3],
    /// 甲板材质标识。
    pub material: MaterialId,
    /// 甲板材质参数（静/动摩擦与恢复系数）。
    pub material_def: MaterialDef,
    /// 当前是否与乘员脚底接触。
    pub contacting: bool,
    /// 可选的水平甲板顶面高度（格子 `Y` 坐标），用于落地与离地判定。
    pub floor_y: Option<f64>,
}

impl CabinDeck {
    /// 构造水平甲板（法线 `+Y`）。
    #[must_use]
    pub fn level(material: MaterialId, material_def: MaterialDef, floor_y: Option<f64>) -> Self {
        Self {
            normal_local: [0.0, 1.0, 0.0],
            material,
            material_def,
            contacting: true,
            floor_y,
        }
    }
}

/// 直格舱内的乘员物理状态（舱体格子坐标与相对速度）。
#[derive(Clone, Debug, PartialEq)]
pub struct CabinOccupant {
    /// 当前约束模式（坐席约束与甲板抓地分开）。
    pub mode: OccupantMode,
    /// 相对舱体格子的位置（格）。
    pub pos_local: [f64; 3],
    /// 相对舱体格子的速度（格/秒）。
    pub vel_local: [f64; 3],
    /// 乘员质量（正有限无量纲单位）。
    pub mass: f32,
    /// 乘员鞋底/身体材质标识。
    pub material: MaterialId,
    /// 乘员材质参数。
    pub material_def: MaterialDef,
    /// 当前是否贴合甲板。
    pub on_deck: bool,
    /// 上一物理步的接触求解结果。
    pub last_contact: Option<ContactResult>,
    /// 可选的舱壁内边界 `(min, max)`，防止穿墙。
    pub bounds_local: Option<([f64; 3], [f64; 3])>,
}

impl CabinOccupant {
    /// 在甲板上创建未固定乘员。
    #[must_use]
    pub fn on_deck(
        pos_local: [f64; 3],
        vel_local: [f64; 3],
        material: MaterialId,
        material_def: MaterialDef,
    ) -> Self {
        Self {
            mode: OccupantMode::Deck,
            pos_local,
            vel_local,
            mass: 1.0,
            material,
            material_def,
            on_deck: true,
            last_contact: None,
            bounds_local: None,
        }
    }

    /// 在驾驶位创建受坐席约束锁定的乘员。
    #[must_use]
    pub fn seated(seat_local: [f64; 3], material: MaterialId, material_def: MaterialDef) -> Self {
        let mut occ = Self::on_deck(seat_local, [0.0; 3], material, material_def);
        occ.seat(seat_local);
        occ
    }

    /// 坐到指定座位上，切换为刚性坐席约束并清零相对速度与接触载荷。
    pub fn seat(&mut self, seat_local: [f64; 3]) {
        self.mode = OccupantMode::Seated { seat_local };
        (
            self.pos_local,
            self.vel_local,
            self.on_deck,
            self.last_contact,
        ) = (seat_local, [0.0; 3], false, None);
    }

    /// 离座并落到 `deck_pos_local`：相对速度为零，外层速度经 [`Self::to_outer`] 单次叠加舱体速度。
    pub fn unseat(&mut self, deck_pos_local: [f64; 3]) {
        self.mode = OccupantMode::Deck;
        (
            self.pos_local,
            self.vel_local,
            self.on_deck,
            self.last_contact,
        ) = (deck_pos_local, [0.0; 3], true, None);
    }

    /// 沿给定甲板法线起跳：保留切向相对速度，解除接触载荷。
    pub fn jump(&mut self, normal_local: [f32; 3], speed: f64) {
        if matches!(self.mode, OccupantMode::Seated { .. }) {
            return;
        }
        let Some(n) = unit3(normal_local.map(f64::from)) else {
            return;
        };
        for (v, dir) in self.vel_local.iter_mut().zip(n) {
            *v += dir * speed;
        }
        (self.on_deck, self.last_contact) = (false, None);
    }

    /// 单次转换到外层世界坐标与速度（离座、起跳、走下舱门共用）。
    #[must_use]
    pub fn to_outer(&self, placed: &Placed) -> Mover {
        leave_cabin_mover(placed, self.pos_local, self.vel_local)
    }

    /// 从外层世界坐标与速度单次转换进入直格舱。
    #[must_use]
    pub fn from_outer(
        placed: &Placed,
        outer: Mover,
        material: MaterialId,
        material_def: MaterialDef,
    ) -> Self {
        let inner = enter_frame(placed, outer);
        Self::on_deck(inner.at, inner.velocity, material, material_def)
    }

    /// 走下舱门时保留当前外层速度，不做重置。
    #[must_use]
    pub fn step_off_door(&self, placed: &Placed) -> Mover {
        self.to_outer(placed)
    }
}

/// 将直格舱内一点与相对速度单次换算到外层世界。
#[must_use]
pub fn leave_cabin_mover(placed: &Placed, pos_local: [f64; 3], vel_local: [f64; 3]) -> Mover {
    leave_frame(
        placed,
        Mover {
            at: pos_local,
            velocity: vel_local,
        },
    )
}

/// 推进直格舱乘员一个固定物理步（`dt` 秒）。
///
/// # Errors
///
/// 参数非有限、质量/步长非正或法线无效时返回 [`PhysicsError::InvalidValue`]。
pub fn step_cabin_occupant(
    occ: &mut CabinOccupant,
    sample: &FrameSample,
    deck: &CabinDeck,
    overrides: &[MaterialPairOverride],
    wish_tangent_accel: [f64; 3],
    dt: f64,
) -> Result<Option<ContactResult>, PhysicsError> {
    if !dt.is_finite() || dt <= 0.0 {
        return Err(PhysicsError::InvalidValue("物理步长必须为正有限值".into()));
    }
    sample.validate()?;
    if let OccupantMode::Seated { seat_local } = occ.mode {
        occ.pos_local = seat_local;
        occ.vel_local = [0.0; 3];
        occ.on_deck = false;
        occ.last_contact = None;
        return Ok(None);
    }
    let n = unit3(deck.normal_local.map(f64::from))
        .ok_or_else(|| PhysicsError::InvalidValue("甲板法线必须为非零有限向量".into()))?;
    let a_frame = frame_accel(sample, occ.pos_local, occ.vel_local);
    let a_free: [f64; 3] = std::array::from_fn(|i| a_frame[i] + wish_tangent_accel[i]);
    let v_n = dot3(occ.vel_local, n);
    let touching_height = deck.floor_y.is_none_or(|y| occ.pos_local[1] <= y + 1e-6);
    let contacting = deck.contacting && touching_height && v_n <= 1e-9;

    let normal_load = if contacting {
        normal_load_from_accel(occ.mass, a_frame.map(|v| v as f32), n.map(|v| v as f32))?
    } else {
        0.0
    };
    let effective = resolve_material_pair(
        &occ.material,
        occ.material_def,
        &deck.material,
        deck.material_def,
        overrides,
    )?;

    let a_free_t = proj_tangent(a_free, n);
    let ext_t: [f32; 3] = a_free_t.map(|v| (f64::from(occ.mass) * v * dt) as f32);
    let input = ContactInput {
        contacting: contacting && normal_load > 0.0,
        mass: occ.mass,
        dt: dt as f32,
        normal_local: n.map(|v| v as f32),
        normal_load,
        rel_vel_local: occ.vel_local.map(|v| v as f32),
        external_tangent_impulse: ext_t,
        material_a: occ.material.clone(),
        material_b: deck.material.clone(),
        effective,
    };
    let res = solve_contact(&input)?;
    let mass = f64::from(occ.mass);
    if res.state != ContactState::None {
        let fric: [f64; 3] = res.friction_impulse.map(f64::from);
        let v_t = proj_tangent(occ.vel_local, n);
        occ.vel_local = std::array::from_fn(|i| v_t[i] + a_free_t[i] * dt + fric[i] / mass);
        occ.on_deck = true;
    } else {
        occ.vel_local = std::array::from_fn(|i| occ.vel_local[i] + a_free[i] * dt);
        occ.on_deck = false;
    }
    occ.pos_local = std::array::from_fn(|i| occ.pos_local[i] + occ.vel_local[i] * dt);
    if let Some(y) = deck.floor_y {
        if occ.pos_local[1] < y && occ.vel_local[1] <= 0.0 {
            occ.pos_local[1] = y;
            occ.vel_local[1] = 0.0;
            occ.on_deck = true;
        }
    }
    clamp_bounds(occ);
    occ.last_contact = Some(res.clone());
    Ok(Some(res))
}

fn clamp_bounds(occ: &mut CabinOccupant) {
    let Some((lo, hi)) = occ.bounds_local else {
        return;
    };
    for i in 0..3 {
        if occ.pos_local[i] < lo[i] {
            occ.pos_local[i] = lo[i];
            if occ.vel_local[i] < 0.0 {
                occ.vel_local[i] = 0.0;
            }
        } else if occ.pos_local[i] > hi[i] {
            occ.pos_local[i] = hi[i];
            if occ.vel_local[i] > 0.0 {
                occ.vel_local[i] = 0.0;
            }
        }
    }
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = dot3(v, v).sqrt();
    (len.is_finite() && len > 1e-12).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

fn proj_tangent(v: [f64; 3], n: [f64; 3]) -> [f64; 3] {
    let d = dot3(v, n);
    [v[0] - n[0] * d, v[1] - n[1] * d, v[2] - n[2] * d]
}
