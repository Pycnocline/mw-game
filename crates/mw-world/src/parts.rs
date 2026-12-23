//! 多盒子模型方块。每个盒子有自己的六面纹理，
//! 可按六个方向的连接掩码，朝接受连接的相邻方块伸出“臂”。
//!
//! 数据全部是普通整数，由资源包加载器填入；本模块只负责校验、旋转辅助、
//! 连接判断，以及给碰撞、选中和网格取盒子。盒子坐标单位为 1/32 格。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, Face};
use crate::state::{Aabb, Shape, UNITS};
use crate::tilt::Tilt;
use crate::world::BlockAccess;

/// 一个带六面纹理的盒子。纹理顺序同 [`Face::ALL`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PartBox {
    /// 盒子范围，单位 1/32 格。
    pub aabb: Aabb,
    /// 六面纹理槽位，顺序同 `Face::ALL`。
    pub textures: [u32; 6],
    /// 倾斜（挂墙的火把）；大多数盒子是 [`Tilt::NONE`]。
    pub tilt: Tilt,
    /// 会发光的部分（灯芯）。只要有一个盒子标了，自发光就只算标了的盒子，其余照常受光。
    pub glow: bool,
    /// 这个盒子是一团火苗：不画盒面，改画会跳动的面片，见 `flame_mesh`。
    pub flame: bool,
}

/// 一个方块里最多的主体盒子数。
pub const MAX_BOXES: usize = 32;
/// 每个方向的臂最多的盒子数。
pub const MAX_ARM_BOXES: usize = 8;

/// 连接臂：`group` 相同的方块互相连接，`boxes[i]` 是朝 `Face::ALL[i]` 方向伸出的那一截。
/// 臂由加载器用 [`rotate_arm`] 从 +X 方向的一份定义旋转得到。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Arms {
    /// 连接组编号，须小于 32。
    pub group: u8,
    /// 朝 `Face::ALL` 各方向伸出的臂盒子。
    pub boxes: [Vec<PartBox>; 6],
}

/// 多盒子形状。没有 `arms` 时是静态模型；有 `arms` 时按连接掩码加臂。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PartsShape {
    boxes: Vec<PartBox>,
    arms: Option<Arms>,
    core: Vec<Aabb>,
}

impl PartsShape {
    /// 校验并创建：主体 1..=32 个盒子、每个方向的臂至多 8 个，盒子坐标在 0..=16 内且不为空。
    pub fn new(boxes: Vec<PartBox>, arms: Option<Arms>) -> Result<PartsShape, String> {
        if boxes.is_empty() || boxes.len() > MAX_BOXES {
            return Err(format!(
                "主体盒子数须在 1..={MAX_BOXES}，实际 {}",
                boxes.len()
            ));
        }
        let mut all: Vec<&PartBox> = boxes.iter().collect();
        if let Some(a) = &arms {
            if a.group >= 32 {
                return Err("连接组编号须小于 32".into());
            }
            for list in &a.boxes {
                if list.len() > MAX_ARM_BOXES {
                    return Err(format!("臂的盒子数不得超过 {MAX_ARM_BOXES}"));
                }
                all.extend(list.iter());
            }
        }
        for b in all {
            let ok = (0..3).all(|k| b.aabb.min[k] < b.aabb.max[k] && b.aabb.max[k] <= UNITS);
            if !ok {
                return Err(format!("盒子范围不合法：{:?}", b.aabb));
            }
            b.tilt.validate()?;
        }
        let core = boxes.iter().map(|b| b.tilt.bounds(&b.aabb)).collect();
        Ok(PartsShape { boxes, arms, core })
    }

    /// 四个方向的臂都算进碰撞范围，不管连没连上：碰撞按编号取，不知道邻居。
    /// 栅栏用它，免得玩家从两根立柱之间的横杆里穿过去。
    pub fn with_solid_arms(mut self) -> PartsShape {
        let arms = self.arms.iter().flat_map(|a| a.boxes.iter().flatten());
        self.core.extend(arms.map(|b| b.tilt.bounds(&b.aabb)));
        self
    }

    /// 主体盒子。
    pub fn boxes(&self) -> &[PartBox] {
        &self.boxes
    }

    /// 参与碰撞的范围：主体盒子，栅栏另加四面的臂。
    pub fn core_aabbs(&self) -> &[Aabb] {
        &self.core
    }

    /// 连接臂；没有连接臂的形状为 `None`。
    pub fn arms(&self) -> Option<&Arms> {
        self.arms.as_ref()
    }

    /// 绕竖直轴顺时针（从上往下看）转 `quarter_turns` 个 90°，北转向东。
    /// 按朝北作一份模型，由此得到四个朝向的变体。
    pub fn rotated_y(&self, quarter_turns: u8) -> PartsShape {
        let rot = |l: &[PartBox]| {
            l.iter()
                .map(|b| turn_y(b, quarter_turns))
                .collect::<Vec<_>>()
        };
        let arms = self.arms.as_ref().map(|a| Arms {
            group: a.group,
            boxes: std::array::from_fn(|i| {
                // 臂的方向也随之转动：新方向 i 来自旧方向 i 反向转回去。
                let to = Face::ALL[i];
                let from = (0..quarter_turns % 4).fold(to, |f, _| turn_face_back(f));
                let idx = Face::ALL.iter().position(|&x| x == from).unwrap();
                rot(&a.boxes[idx])
            }),
        });
        PartsShape::new(rot(&self.boxes), arms).expect("旋转不改变合法性")
    }
}

fn turn_face(f: Face) -> Face {
    match f {
        Face::PosX => Face::PosZ,
        Face::PosZ => Face::NegX,
        Face::NegX => Face::NegZ,
        Face::NegZ => Face::PosX,
        other => other,
    }
}

fn turn_face_back(f: Face) -> Face {
    (0..3).fold(f, |g, _| turn_face(g))
}

fn face_index(f: Face) -> usize {
    Face::ALL.iter().position(|&x| x == f).unwrap()
}

/// 顺时针转 `n` 个 90°。点 (x, z) 变为 (UNITS - z, x)，方向 +x 变 +z，-z 变 +x。
fn turn_y(b: &PartBox, n: u8) -> PartBox {
    let mut out = *b;
    for _ in 0..n % 4 {
        let (lo, hi) = (out.aabb.min, out.aabb.max);
        out.aabb = Aabb::new([UNITS - hi[2], lo[1], lo[0]], [UNITS - lo[2], hi[1], hi[0]]);
        let mut t = [0u32; 6];
        for f in Face::ALL {
            t[face_index(turn_face(f))] = out.textures[face_index(f)];
        }
        out.textures = t;
        out.tilt = out.tilt.rotated_y(1);
    }
    out
}

/// 把按 +X 方向作的一截臂转到朝 `to` 方向。做法是交换坐标轴并在朝负向时镜像，
/// 对盒子来说结果与旋转相同；侧面贴图的朝向可能因此镜像，臂应尽量左右对称。
pub fn rotate_arm(authored: &[PartBox], to: Face) -> Vec<PartBox> {
    let (n, _, _) = to.axes();
    let a = (0..3).find(|&k| n[k] != 0).unwrap();
    let negative = n[a] < 0;
    authored
        .iter()
        .map(|b| {
            let (mut lo, mut hi) = (b.aabb.min, b.aabb.max);
            lo.swap(0, a);
            hi.swap(0, a);
            if negative {
                let (l, h) = (UNITS - hi[a], UNITS - lo[a]);
                lo[a] = l;
                hi[a] = h;
            }
            let mut t = [0u32; 6];
            for (old, f) in Face::ALL.iter().enumerate() {
                let (fnv, _, _) = f.axes();
                let ax = (0..3).find(|&k| fnv[k] != 0).unwrap();
                let nax = if ax == 0 {
                    a
                } else if ax == a {
                    0
                } else {
                    ax
                };
                let positive = (fnv[ax] > 0) != (negative && nax == a);
                let nf = Face::ALL
                    .iter()
                    .position(|g| {
                        let (gn, _, _) = g.axes();
                        gn[nax] != 0 && (gn[nax] > 0) == positive
                    })
                    .unwrap();
                t[nf] = b.textures[old];
            }
            PartBox {
                aabb: Aabb::new(lo, hi),
                textures: t,
                tilt: Tilt::NONE,
                glow: b.glow,
                flame: b.flame,
            }
        })
        .collect()
}

fn parts_of(registry: &dyn BlockRegistry, id: BlockId) -> Option<&PartsShape> {
    match &registry.def(id)?.shape {
        Shape::Parts(p) => Some(p),
        _ => None,
    }
}

/// 方块 `pos` 的连接掩码：第 i 位表示朝 `Face::ALL[i]` 方向有连接。
/// 相邻方块是同一连接组的多盒子方块，或其 `link_groups` 含本组时连接。无臂的形状返回 0。
pub fn connection_mask(world: &dyn BlockAccess, registry: &dyn BlockRegistry, pos: BlockPos) -> u8 {
    let Some(id) = world.block(pos) else {
        return 0;
    };
    let Some(arms) = parts_of(registry, id).and_then(|p| p.arms()) else {
        return 0;
    };
    let mut mask = 0;
    let cut = world.cut_faces(pos);
    for (i, f) in Face::ALL.iter().enumerate() {
        // 任一侧断开就不连。`i ^ 1` 是对面的下标。
        if cut & (1 << i) != 0 || world.cut_faces(pos.neighbor(*f)) & (1 << (i ^ 1)) != 0 {
            continue;
        }
        let Some(nb) = world.block(pos.neighbor(*f)) else {
            continue;
        };
        let same = parts_of(registry, nb)
            .and_then(|p| p.arms())
            .is_some_and(|a| a.group == arms.group);
        let linked = registry
            .def(nb)
            .is_some_and(|d| d.link_groups & (1 << arms.group) != 0);
        if same || linked {
            mask |= 1 << i;
        }
    }
    mask
}

/// 方块 `pos` 实际生效的全部盒子：主体加上已连接方向的臂。非多盒子方块返回空。
pub fn parts_boxes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Vec<PartBox> {
    let Some(id) = world.block(pos) else {
        return Vec::new();
    };
    let Some(shape) = parts_of(registry, id) else {
        return Vec::new();
    };
    let mut out = shape.boxes().to_vec();
    if let Some(arms) = shape.arms() {
        let mask = connection_mask(world, registry, pos);
        for i in (0..6).filter(|i| mask & (1 << i) != 0) {
            out.extend_from_slice(&arms.boxes[i]);
        }
    }
    out
}
