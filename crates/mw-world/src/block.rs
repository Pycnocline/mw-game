//! 方块编号与注册表。编号只在一个世界的存档内稳定，存档应保存名称表。

use std::collections::HashMap;
mod link;

use crate::coords::Face;
use crate::fluid_def::{FluidInfo, FluidKindDef};
use crate::state::{placement_index, Aabb, Placement, Shape, StateInfo};
use crate::tool::HarvestReq;

/// 方块编号，0 恒为空气。32 位，足够容纳几十万种方块加上它们的状态变体。
/// 编号只在一个世界的存档内稳定，存档写名称表，见 [`crate::NameTable`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u32);

/// 白光。
pub const WHITE: [u8; 3] = [255; 3];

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
        }
    }
}

/// 只读的方块属性查询。其他模块只依赖这个接口。
pub trait BlockRegistry {
    fn def(&self, id: BlockId) -> Option<&BlockDef>;
    fn lookup(&self, name: &str) -> Option<BlockId>;
    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// 未登记的编号按空气处理。
    fn is_opaque(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.opaque)
    }
    fn is_solid(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.solid)
    }
    fn is_liquid(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.liquid)
    }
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
    fn is_translucent(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.translucent)
    }
    fn is_waving(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.waving)
    }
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
            },
            _ => &[],
        }
    }
    /// 是否由盒子拼成（半砖、楼梯），这类方块由专门的网格路径输出。
    fn is_partial(&self, id: BlockId) -> bool {
        self.def(id)
            .is_some_and(|d| d.visible && matches!(d.shape, Shape::Boxes(_) | Shape::Parts(_)))
    }
    /// 方块的 `face` 面是否整面遮住格子的这一面，相邻方块据此决定要不要画贴着它的面。
    fn face_occludes(&self, id: BlockId, face: Face) -> bool {
        match self.def(id) {
            Some(d) if d.opaque => true,
            Some(d) if d.solid && !d.translucent => match &d.shape {
                Shape::Boxes(b) => b.iter().any(|x| x.covers_face(face)),
                Shape::Parts(p) => p.core_aabbs().iter().any(|x| x.covers_face(face)),
                Shape::Full => false,
            },
            _ => false,
        }
    }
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
    /// 某类流体某液位对应的方块，液位 1..=8，8 为源。
    fn fluid_block(&self, _kind: u8, _level: u8) -> Option<BlockId> {
        None
    }
    fn is_visible(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.visible)
    }
}

/// 默认注册表。创建时已含空气。
pub struct Registry {
    pub(crate) defs: Vec<BlockDef>,
    names: HashMap<String, BlockId>,
    pub(crate) fluid_kinds: Vec<FluidKindDef>,
    pub(crate) fluid_blocks: Vec<[BlockId; 8]>,
    shapes: HashMap<Vec<Aabb>, Shape>,
    coloured: bool,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    pub fn new() -> Self {
        let air = BlockDef {
            solid: false,
            opaque: false,
            visible: false,
            textures: [0; 6],
            break_ms: UNBREAKABLE,
            ..BlockDef::solid("base:air", 0)
        };
        let mut r = Self {
            defs: Vec::new(),
            names: HashMap::new(),
            fluid_kinds: Vec::new(),
            fluid_blocks: Vec::new(),
            shapes: HashMap::new(),
            coloured: false,
        };
        r.register(air).expect("空气必须能登记");
        r
    }

    /// 相同的盒子组合只存一份，几十万个变体共用少数几种形状。
    pub fn intern_shape(&mut self, boxes: Vec<Aabb>) -> Shape {
        self.shapes
            .entry(boxes.clone())
            .or_insert_with(|| Shape::Boxes(boxes.into()))
            .clone()
    }

    /// 换掉已登记方块的形状。资源包的三维模型在方块登记之后载入，用它填进来。
    pub fn set_shape(&mut self, id: BlockId, shape: Shape) -> Result<(), String> {
        let def = self
            .defs
            .get_mut(id.0 as usize)
            .ok_or_else(|| format!("没有编号为 {} 的方块", id.0))?;
        def.shape = shape;
        Ok(())
    }

    /// 登记新方块。名称重复或编号用尽时返回错误。
    pub fn register(&mut self, def: BlockDef) -> Result<BlockId, String> {
        if self.names.contains_key(&def.name) {
            return Err(format!("方块名称重复：{}", def.name));
        }
        let id = u32::try_from(self.defs.len()).map_err(|_| "方块编号已用尽".to_string())?;
        let id = BlockId(id);
        self.coloured |= def.emission > 0 && def.emission_color != WHITE;
        self.names.insert(def.name.clone(), id);
        self.defs.push(def);
        Ok(id)
    }
}

impl BlockRegistry for Registry {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.defs.get(id.0 as usize)
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.names.get(name).copied()
    }
    fn has_coloured_light(&self) -> bool {
        self.coloured
    }
    fn len(&self) -> usize {
        self.defs.len()
    }
    fn fluid_kind(&self, kind: u8) -> Option<&FluidKindDef> {
        self.fluid_kinds.get(kind as usize)
    }
    fn fluid_block(&self, kind: u8, level: u8) -> Option<BlockId> {
        let row = self.fluid_blocks.get(kind as usize)?;
        (1..=8).contains(&level).then(|| row[level as usize - 1])
    }
}
