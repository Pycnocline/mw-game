//! 方块编号与注册表。编号只在一个世界的存档内稳定，存档应保存名称表。

mod link;
mod registry;
pub use registry::Registry;

use crate::body::Body;
use crate::coords::Face;
use crate::finish::BlockFinish;
use crate::fluid_def::{FluidClass, FluidInfo, FluidKindDef};
use crate::hull::Hull;
use crate::state::{placement_index, Aabb, Placement, Shape, StateInfo};
use crate::tool::HarvestReq;

/// 方块编号，0 恒为空气。只在一个世界的存档内稳定，存档写名称表，见 [`crate::NameTable`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u32);

/// 白光。
pub const WHITE: [u8; 3] = [255; 3];

/// 空气的方块编号，恒为 0。
pub const AIR: BlockId = BlockId(0);

/// 方块的静态属性。纹理只是逻辑槽位编号，由渲染器映射到图集。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockDef {
    /// 稳定的内部名称，如 `base:stone`。
    pub name: String,
    /// 参与碰撞与选中。
    pub solid: bool,
    /// 完全遮挡相邻面。
    pub opaque: bool,
    /// 是否生成可见网格。
    pub visible: bool,
    /// 六个面的纹理槽位，顺序同 [`crate::Face::ALL`]。
    pub textures: [u32; 6],
    /// 液体：可进入、可浮游，不参与碰撞与选中。
    pub liquid: bool,
    /// 徒手挖掘所需的游戏毫秒数，0 为瞬间破坏，[`UNBREAKABLE`] 为不可破坏。
    pub break_ms: u32,
    /// 可被玩家使用（右键交互），如容器。
    pub usable: bool,
    /// 半透明（水、玻璃）：单独成组绘制，同种相邻面不生成。
    pub translucent: bool,
    /// 随风摆动（植物）。
    pub waving: bool,
    /// 自身发出的方块光，0..=15。
    pub emission: u8,
    /// 自身光的颜色，各通道 0..=255，默认白色。只影响显示的色调，不影响亮度与传播。
    pub emission_color: [u8; 3],
    /// 本方块接受哪些连接组的臂（按位，第 g 位对应组 g）。
    pub link_groups: u32,
    /// 几何形状。整格方块为 [`Shape::Full`]。
    pub shape: Shape,
    /// 若属于状态族，给出族与序号。
    pub state: Option<StateInfo>,
    /// 光穿过这一格时在常规衰减之外多损失的等级（水、烟雾），0..=14。
    pub light_filter: u8,
    /// 若是流体，给出类别与液位。
    pub fluid: Option<FluidInfo>,
    /// 重力方块（沙、砂砾）：下方没有支撑时逐格下落，见 [`crate::gravity`]。
    pub falling: bool,
    /// 需要支撑：正下方不是整格实心方块时自己掉落成物品（花草、作物），见 [`crate::support`]。
    pub needs_support: bool,
    /// 采集门槛：需要对应工具与最低等级才能按正常速度挖掘并掉落。
    pub harvest: Option<HarvestReq>,
    /// 坡面连草、蓬松树叶等附加画法，由资源包填。
    pub finish: BlockFinish,
    /// 占好几格的整机里的角色，单格方块为空，见 [`crate::body`]。
    pub body: Option<Body>,
    /// 整机主格的真实外形；为空时整机每一格都按实心算，见 [`crate::hull`]。
    pub hull: Option<Hull>,
}

/// 不可破坏的挖掘时间。
pub const UNBREAKABLE: u32 = u32::MAX;

impl BlockDef {
    /// 实心不透明方块，六面同一纹理。
    pub fn solid(name: &str, texture: u32) -> Self {
        Self {
            name: name.into(),
            solid: true,
            opaque: true,
            visible: true,
            textures: [texture; 6],
            liquid: false,
            break_ms: 1000,
            usable: false,
            translucent: false,
            waving: false,
            emission: 0,
            emission_color: WHITE,
            link_groups: 0,
            shape: Shape::Full,
            state: None,
            light_filter: 0,
            fluid: None,
            falling: false,
            needs_support: false,
            harvest: None,
            finish: BlockFinish::default(),
            body: None,
            hull: None,
        }
    }
}

/// 只读的方块属性查询。其他模块只依赖这个接口。
pub trait BlockRegistry: Send + Sync {
    /// 方块属性；未登记的编号为 `None`。
    fn def(&self, id: BlockId) -> Option<&BlockDef>;
    /// 按名称查找方块编号；名称未登记时为 `None`。
    fn lookup(&self, name: &str) -> Option<BlockId>;
    /// 登记的方块数，含空气。
    fn len(&self) -> usize;

    /// 是否没有登记任何方块。
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// 未登记的编号按空气处理。
    fn is_opaque(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.opaque)
    }
    /// 是否实心，参与碰撞与选中。
    fn is_solid(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.solid)
    }
    /// 是否为液体。
    fn is_liquid(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.liquid)
    }
    /// 是否可被玩家右键使用，如容器。
    fn is_usable(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.usable)
    }
    /// 挖掘毫秒数。未登记的编号与空气一样不可破坏。
    fn break_ms(&self, id: BlockId) -> u32 {
        self.def(id).map_or(UNBREAKABLE, |d| d.break_ms)
    }
    /// 采集门槛，默认无需工具。
    fn harvest(&self, id: BlockId) -> Option<HarvestReq> {
        self.def(id).and_then(|d| d.harvest)
    }
    /// 是否半透明。
    fn is_translucent(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.translucent)
    }
    /// 是否随风摆动（植物）。
    fn is_waving(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.waving)
    }
    /// 自发光等级，0..=15。
    fn emission(&self, id: BlockId) -> u8 {
        self.def(id).map_or(0, |d| d.emission.min(15))
    }
    /// 方块光的颜色，默认白色。
    fn emission_color(&self, id: BlockId) -> [u8; 3] {
        self.def(id).map_or(WHITE, |d| d.emission_color)
    }
    /// 是否登记过非白色的发光方块；为否时网格生成可以跳过光色计算。
    fn has_coloured_light(&self) -> bool {
        false
    }
    /// 碰撞与选中用的盒子，单位 1/32 格。不实心的方块没有盒子。
    fn collision_boxes(&self, id: BlockId) -> &[Aabb] {
        const FULL: [Aabb; 1] = [Aabb::FULL];
        match self.def(id) {
            Some(d) if d.solid => match &d.shape {
                Shape::Full => &FULL,
                Shape::Boxes(b) => b,
                Shape::Parts(p) => p.core_aabbs(),
                Shape::Cross(_) => &[],
            },
            _ => &[],
        }
    }
    /// 是否非整格（半砖、楼梯、花草面片），这类方块由专门的网格路径输出。
    fn is_partial(&self, id: BlockId) -> bool {
        self.def(id)
            .is_some_and(|d| d.visible && !matches!(d.shape, Shape::Full))
    }
    /// 方块的 `face` 面是否整面遮住格子的这一面，相邻方块据此决定要不要画贴着它的面。
    fn face_occludes(&self, id: BlockId, face: Face) -> bool {
        match self.def(id) {
            Some(d) if d.opaque => true,
            Some(d) if d.solid && !d.translucent => match &d.shape {
                Shape::Boxes(b) => b.iter().any(|x| x.covers_face(face)),
                Shape::Parts(p) => p.core_aabbs().iter().any(|x| x.covers_face(face)),
                Shape::Full | Shape::Cross(_) => false,
            },
            _ => false,
        }
    }
    /// 所在状态族的位置；不属于状态族时为 `None`。
    fn state(&self, id: BlockId) -> Option<StateInfo> {
        self.def(id).and_then(|d| d.state)
    }
    /// 同一状态族里序号为 `index` 的变体。
    fn variant(&self, id: BlockId, index: u8) -> Option<BlockId> {
        let st = self.state(id)?;
        (index < st.kind.variants()).then(|| BlockId(st.first.0 + index as u32))
    }
    /// 放置 `id` 所在的族时按环境选出的变体。不属于状态族的方块原样返回。
    fn placement(&self, id: BlockId, ctx: &Placement) -> BlockId {
        match self.state(id) {
            Some(st) => self
                .variant(id, placement_index(st.kind, ctx))
                .unwrap_or(id),
            None => id,
        }
    }
    /// 光穿过这一格时额外损失的等级，0..=14。
    fn light_filter(&self, id: BlockId) -> u8 {
        self.def(id).map_or(0, |d| d.light_filter.min(14))
    }
    /// 方块若是流体，给出类别与液位。
    fn fluid(&self, id: BlockId) -> Option<FluidInfo> {
        self.def(id).and_then(|d| d.fluid)
    }
    /// 流体类别的参数。
    fn fluid_kind(&self, _kind: u8) -> Option<&FluidKindDef> {
        None
    }
    /// 流体方块的物理分类；非液体方块返回 `None`。
    fn fluid_class(&self, id: BlockId) -> Option<FluidClass> {
        let def = self.def(id)?;
        if !def.liquid {
            return None;
        }
        def.fluid
            .and_then(|f| self.fluid_kind(f.kind))
            .map(|k| k.class)
            .or(Some(FluidClass::Water))
    }
    /// 某类流体某液位对应的方块，液位 1..=8，8 为源。
    fn fluid_block(&self, _kind: u8, _level: u8) -> Option<BlockId> {
        None
    }
    /// 含水方块（水草等）所在的流体方块：它自己带流体信息，却不是那类流体本身。
    /// 放置时原格须是这个方块，拆掉后原格变回它。
    fn submerged_in(&self, id: BlockId) -> Option<BlockId> {
        let f = self.fluid(id)?;
        self.fluid_block(f.kind, f.level).filter(|&w| w != id)
    }
    /// 方块在整机里的角色。
    fn body(&self, id: BlockId) -> Option<&Body> {
        self.def(id).and_then(|d| d.body.as_ref())
    }
    /// 是否可见，参与网格生成。
    fn is_visible(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.visible)
    }
}
