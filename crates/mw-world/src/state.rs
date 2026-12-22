//! 方块状态与形状。朝向、轴向、半砖和楼梯都登记为一族连续编号的方块：
//! 状态就是编号的一部分，区块存储、存档和网格不需要额外状态数组，
//! 玩家放置时按视线和点击位置选择族内的变体。

use std::sync::Arc;

use crate::block::{BlockDef, BlockId, BlockRegistry, Registry};
use crate::coords::Face;

/// 每格的分辨率：盒子坐标以 1/32 格为单位。
pub const UNITS: u8 = 32;

/// 坐标轴对齐的盒子，单位 1/32 格，0..=32。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Aabb {
    pub min: [u8; 3],
    pub max: [u8; 3],
}

impl Aabb {
    pub const FULL: Aabb = Aabb {
        min: [0; 3],
        max: [UNITS; 3],
    };

    pub const fn new(min: [u8; 3], max: [u8; 3]) -> Self {
        Self { min, max }
    }

    /// 以格内小数坐标给出的范围，供碰撞与选中使用。
    pub fn to_f32(self) -> ([f32; 3], [f32; 3]) {
        (
            self.min.map(|v| v as f32 / UNITS as f32),
            self.max.map(|v| v as f32 / UNITS as f32),
        )
    }

    /// 盒子的 `face` 面是否贴着格边界并铺满整个格面。
    pub fn covers_face(&self, face: Face) -> bool {
        let (n, _, _) = face.axes();
        let a = (0..3).find(|&a| n[a] != 0).unwrap();
        let on_edge = if n[a] > 0 {
            self.max[a] == UNITS
        } else {
            self.min[a] == 0
        };
        on_edge
            && (0..3)
                .filter(|&o| o != a)
                .all(|o| self.min[o] == 0 && self.max[o] == UNITS)
    }
}

/// 方块的几何形状。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 整格立方体，由逐面与合并面网格输出。
    Full,
    /// 一组盒子（半砖、楼梯等），用于碰撞、选中和网格。
    Boxes(Arc<[Aabb]>),
    /// 多盒子模型，每个盒子有自己的六面纹理，见 [`crate::parts`]。
    Parts(Arc<crate::parts::PartsShape>),
    /// 两片交叉的对角面片（花草）。盒子是贴图里有像素的范围，只用于点选与线框。
    Cross(Aabb),
}

/// 状态族的种类。变体顺序固定，见各项说明。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateKind {
    /// 水平朝向：0 北（前面朝 -z）、1 东（+x）、2 南（+z）、3 西（-x）。
    Facing4,
    /// 六向朝向：0..=3 同上，4 上，5 下。
    Facing6,
    /// 轴向：0 沿 y（默认），1 沿 x，2 沿 z。两端用顶面与底面纹理，侧面用 +x 面纹理。
    Axis,
    /// 半砖：0 下半，1 上半，2 叠成整格。
    Slab,
    /// 楼梯：编号 = 半 × 4 + 朝向，半 0 在下、1 在上，朝向为台阶升高的方向（0 北、1 东、2 南、3 西）。
    Stairs,
    /// 贴装物（火把）：0..=3 贴在北、东、南、西面的墙上，4 立在下方地面，见 [`crate::mount`]。
    Mounted,
}

impl StateKind {
    pub fn variants(self) -> u8 {
        match self {
            StateKind::Facing4 => 4,
            StateKind::Facing6 => 6,
            StateKind::Axis | StateKind::Slab => 3,
            StateKind::Stairs => 8,
            StateKind::Mounted => 5,
        }
    }

    fn labels(self) -> &'static [&'static str] {
        match self {
            StateKind::Facing4 => &["", "east", "south", "west"],
            StateKind::Facing6 => &["", "east", "south", "west", "up", "down"],
            StateKind::Axis => &["", "x", "z"],
            StateKind::Slab => &["", "top", "double"],
            StateKind::Stairs => &[
                "",
                "east",
                "south",
                "west",
                "top",
                "top_east",
                "top_south",
                "top_west",
            ],
            StateKind::Mounted => &["", "east", "south", "west", "floor"],
        }
    }
}

/// 方块在状态族里的位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateInfo {
    /// 族内第一个变体的编号。
    pub first: BlockId,
    pub kind: StateKind,
    pub index: u8,
}

/// 放置时的环境，用来选择变体。
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    /// 玩家水平面朝的方向（四个水平面之一）。
    pub horizontal: Face,
    /// 视线接近垂直时的方向（`PosY` 向上看、`NegY` 向下看），否则为 `None`。
    pub vertical: Option<Face>,
    /// 被点击的面（相对被点击的方块）。
    pub hit_face: Face,
    /// 点击点在被点击方块内的高度比例，0..1。
    pub hit_y: f32,
}

fn yaw_index(f: Face) -> u8 {
    match f {
        Face::NegZ => 0,
        Face::PosX => 1,
        Face::PosZ => 2,
        _ => 3,
    }
}

/// 绕竖直轴顺时针转 `k` 个四分之一圈（北→东→南→西）。
fn rot_y(f: Face, k: u8) -> Face {
    const RING: [Face; 4] = [Face::NegZ, Face::PosX, Face::PosZ, Face::NegX];
    match RING.iter().position(|&r| r == f) {
        Some(i) => RING[(i + k as usize) % 4],
        None => f,
    }
}

/// 前面从北转到上或下：北→上→南→下→北（绕 x 轴）。
fn rot_x(f: Face, up: bool) -> Face {
    const RING: [Face; 4] = [Face::NegZ, Face::PosY, Face::PosZ, Face::NegY];
    match RING.iter().position(|&r| r == f) {
        Some(i) => RING[(i + if up { 1 } else { 3 }) % 4],
        None => f,
    }
}

fn idx(f: Face) -> usize {
    Face::ALL.iter().position(|&x| x == f).unwrap()
}

/// 变体的六面纹理：基础纹理里每个面的图案移到变换后的面上。
fn textures(kind: StateKind, base: [u32; 6], i: u8) -> [u32; 6] {
    let mut out = base;
    match kind {
        StateKind::Facing4 | StateKind::Facing6 if i < 4 => {
            Face::ALL
                .iter()
                .for_each(|&f| out[idx(rot_y(f, i))] = base[idx(f)]);
        }
        StateKind::Facing6 => {
            Face::ALL
                .iter()
                .for_each(|&f| out[idx(rot_x(f, i == 4))] = base[idx(f)]);
        }
        StateKind::Axis if i > 0 => {
            let (cap_a, cap_b, side) = (
                base[idx(Face::PosY)],
                base[idx(Face::NegY)],
                base[idx(Face::PosX)],
            );
            out = [side; 6];
            let (pa, pb) = if i == 1 {
                (Face::PosX, Face::NegX)
            } else {
                (Face::PosZ, Face::NegZ)
            };
            out[idx(pa)] = cap_a;
            out[idx(pb)] = cap_b;
        }
        _ => {}
    }
    out
}

fn stair_boxes(i: u8) -> Vec<Aabb> {
    let (top, facing) = (i >= 4, i % 4);
    let (lo, hi) = if top { (16, 32) } else { (0, 16) };
    let step = match facing {
        0 => ([0, 0], [32, 16]),
        1 => ([16, 0], [32, 32]),
        2 => ([0, 16], [32, 32]),
        _ => ([0, 0], [16, 32]),
    };
    let (ulo, uhi) = if top { (0, 16) } else { (16, 32) };
    vec![
        Aabb::new([0, lo, 0], [32, hi, 32]),
        Aabb::new([step.0[0], ulo, step.0[1]], [step.1[0], uhi, step.1[1]]),
    ]
}

impl Registry {
    /// 登记一族状态变体，返回第一个变体的编号。
    /// 变体 0 沿用 `base` 的名称，其余为 `名称:标签`。`base` 的纹理按变体 0 的朝向给出，
    /// 前面是 -z 面；半砖与楼梯的形状由族决定。
    pub fn register_stateful(
        &mut self,
        base: BlockDef,
        kind: StateKind,
    ) -> Result<BlockId, String> {
        let first = BlockId(u32::try_from(self.len()).map_err(|_| "方块编号已用尽".to_string())?);
        for i in 0..kind.variants() {
            let mut def = base.clone();
            if i > 0 {
                def.name = crate::mount::variant_name(kind, &base.name, kind.labels()[i as usize]);
            }
            def.textures = textures(kind, base.textures, i);
            match kind {
                StateKind::Slab if i == 2 => def.shape = Shape::Full,
                StateKind::Slab => {
                    let (lo, hi) = if i == 0 { (0, 16) } else { (16, 32) };
                    def.shape = self.intern_shape(vec![Aabb::new([0, lo, 0], [32, hi, 32])]);
                    def.opaque = false;
                }
                StateKind::Stairs => {
                    def.shape = self.intern_shape(stair_boxes(i));
                    def.opaque = false;
                }
                _ => {}
            }
            def.state = Some(StateInfo {
                first,
                kind,
                index: i,
            });
            let id = self.register(def)?;
            debug_assert_eq!(id.0, first.0 + i as u32);
        }
        Ok(first)
    }
}

/// 放置时族内应选的变体序号。
pub fn placement_index(kind: StateKind, p: &Placement) -> u8 {
    let front = yaw_index(p.horizontal.opposite());
    let upper = match p.hit_face {
        Face::NegY => true,
        Face::PosY => false,
        _ => p.hit_y >= 0.5,
    };
    match kind {
        StateKind::Facing4 => front,
        StateKind::Facing6 => match p.vertical {
            Some(Face::NegY) => 4,
            Some(Face::PosY) => 5,
            _ => front,
        },
        StateKind::Axis => match p.hit_face {
            Face::PosX | Face::NegX => 1,
            Face::PosZ | Face::NegZ => 2,
            _ => 0,
        },
        StateKind::Slab => upper as u8,
        StateKind::Stairs => (upper as u8) * 4 + yaw_index(p.horizontal),
        StateKind::Mounted => crate::mount::index(p),
    }
}

/// 点在已有半砖的朝向面上继续放同种半砖时，两块叠成整格。返回叠成后的方块。
pub fn merge_slab(
    registry: &dyn BlockRegistry,
    existing: BlockId,
    hit_face: Face,
    placing: BlockId,
) -> Option<BlockId> {
    let (e, p) = (registry.state(existing)?, registry.state(placing)?);
    if e.kind != StateKind::Slab || p.kind != StateKind::Slab || e.first != p.first {
        return None;
    }
    let joins =
        (e.index == 0 && hit_face == Face::PosY) || (e.index == 1 && hit_face == Face::NegY);
    joins.then(|| BlockId(e.first.0 + 2))
}
