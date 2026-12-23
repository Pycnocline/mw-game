//! 旋转大环内壁接触与库仑摩擦求解的公开类型与接触点采样（无远程引力、无触地吸附）。
//!
//! 求解迭代见 `deck_solve.rs`；仅当载具外露角点实际落入内甲板壳层带
//! （`inner_radius <= r <= inner_radius + shell_thickness` 且 `|z| <= half_width`）时产生接触。
use crate::cell::DIRS;
use crate::craft::{Craft, CraftId};
use crate::deck_solve::solve_craft_against_decks;
use crate::grid::step;
use crate::world::World;
use mw_motion::Pose;
use mw_physics::contact::resolve_material_pair;
use mw_physics::{ContactState, MaterialDef, MaterialId, MaterialPairOverride};
use rapier3d::prelude::Vector;
use std::collections::BTreeSet;

/// 默认载具着陆支脚物理材质标识。
pub(crate) const CRAFT_MAT_ID: &str = "base:vehicle_hull";
/// 默认载具着陆支脚材质参数（无弹跳，摩擦由配对表与甲板材质共同决定）。
const CRAFT_MAT_DEF: MaterialDef = MaterialDef {
    static_friction: 1.0,
    kinetic_friction: 1.0,
    restitution: 0.0,
};

/// 供载具求解器查询的旋转大环内甲板几何与材质描述。
#[derive(Clone, Debug, PartialEq)]
pub struct RingDeck {
    /// 大环此刻在世界坐标中的姿态（原点在环心，转轴为局部 `Z` 轴）。
    pub pose: Pose,
    /// 内甲板表面到转轴的半径（格）。
    pub inner_radius: f64,
    /// 内甲板沿局部 `Z` 轴的半宽（格）。
    pub half_width: f64,
    /// 环壳厚度（格）；仅 `r ∈ [inner_radius, inner_radius + shell_thickness]` 视为内壁实体带。
    pub shell_thickness: f64,
    /// 甲板材质标识。
    pub material_id: MaterialId,
    /// 甲板材质参数。
    pub material: MaterialDef,
    /// 可选的材质配对覆盖表（未命中时按 `mw-physics` 默认公式与载具材质合成）。
    pub overrides: Vec<MaterialPairOverride>,
}

impl RingDeck {
    /// 构造带指定有效摩擦与恢复系数的内甲板（不经过平方根衰减）。
    #[must_use]
    pub fn with_effective_material(
        pose: Pose,
        inner_radius: f64,
        half_width: f64,
        shell_thickness: f64,
        material_id: MaterialId,
        effective: MaterialDef,
    ) -> Self {
        let pair = MaterialPairOverride {
            pair: (MaterialId(CRAFT_MAT_ID.to_owned()), material_id.clone()),
            effective,
            source_pack: "mw-vehicle".to_owned(),
        };
        Self {
            pose,
            inner_radius,
            half_width,
            shell_thickness,
            material_id,
            material: effective,
            overrides: vec![pair],
        }
    }

    pub(crate) fn effective_material(&self) -> MaterialDef {
        resolve_material_pair(
            &MaterialId(CRAFT_MAT_ID.to_owned()),
            CRAFT_MAT_DEF,
            &self.material_id,
            self.material,
            &self.overrides,
        )
        .unwrap_or(self.material)
    }
}

/// 单个内甲板接触点的求解结果快照（供诊断与自动化验收核对）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeckContactReport {
    /// 发生接触的载具编号。
    pub craft: CraftId,
    /// 世界坐标接触点 `p`。
    pub point: [f64; 3],
    /// 指向环轴的单位内法线。
    pub normal: [f64; 3],
    /// 接触点相对甲板的切向速度（格/秒，投影到切平面）。
    pub rel_tangent_vel: [f64; 3],
    /// 本步累积施加的法向支持冲量 `Jn`（≥ 0）。
    pub normal_impulse: f64,
    /// 本步累积施加的切向摩擦冲量向量。
    pub friction_impulse: [f64; 3],
    /// 接触摩擦状态（分离 / 静摩擦 / 动摩擦）。
    pub state: ContactState,
}

impl World {
    /// 设置本物理步参与内甲板接触与摩擦求解的旋转大环列表。
    pub fn set_ring_decks(&mut self, decks: Vec<RingDeck>) {
        self.ring_decks = decks;
    }

    /// 清空当前注册的旋转大环列表。
    pub fn clear_ring_decks(&mut self) {
        self.ring_decks.clear();
    }

    /// 最近一次物理步产生的全部内甲板接触求解快照。
    #[must_use]
    pub fn last_deck_contacts(&self) -> &[DeckContactReport] {
        &self.deck_contacts
    }

    /// 对所有载具求解与 `ring_decks` 的内壁接触与库仑摩擦（无接触时零写入）。
    pub(crate) fn solve_ring_decks(&mut self, ids: &[CraftId]) {
        self.deck_contacts.clear();
        if self.ring_decks.is_empty() {
            return;
        }
        let dt = self.dt;
        for &id in ids {
            let Some(c) = self.crafts.get(&id) else {
                continue;
            };
            let corners = hull_corners(c);
            let Some(body) = self.bodies.get_mut(c.body) else {
                continue;
            };
            self.deck_contacts.extend(solve_craft_against_decks(
                id,
                body,
                &corners,
                &self.ring_decks,
                dt,
            ));
        }
    }
}

/// 收集外露实心格的去重角点（载具局部坐标）。
fn hull_corners(c: &Craft) -> Vec<Vector> {
    let mut set: BTreeSet<[i32; 3]> = BTreeSet::new();
    for (cell, data) in c.grid.iter() {
        if !data.solid {
            continue;
        }
        let exposed = DIRS
            .iter()
            .any(|d| !c.grid.get(step(cell, *d)).is_some_and(|n| n.solid));
        if !exposed {
            continue;
        }
        for dx in 0..=1 {
            for dy in 0..=1 {
                for dz in 0..=1 {
                    set.insert([cell[0] + dx, cell[1] + dy, cell[2] + dz]);
                }
            }
        }
    }
    set.into_iter()
        .map(|[x, y, z]| Vector::new(x as f32, y as f32, z as f32))
        .collect()
}
