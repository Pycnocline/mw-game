//! 方块编号与注册表。编号只在一个世界的存档内稳定，存档应保存名称表。

use std::collections::HashMap;

/// 方块编号，0 恒为空气。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u16);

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
    pub textures: [u16; 6],
    /// 液体：可进入、可浮游，不参与碰撞与选中。
    pub liquid: bool,
    /// 徒手挖掘所需的游戏毫秒数，0 为瞬间破坏，[`UNBREAKABLE`] 为不可破坏。
    pub break_ms: u32,
    /// 可被玩家使用（右键交互），如机器、容器。
    pub usable: bool,
    /// 半透明（水、玻璃）：单独成组绘制，同种相邻面不生成。
    pub translucent: bool,
    /// 随风摆动（植物）。
    pub waving: bool,
    /// 自身发出的方块光，0..=15。
    pub emission: u8,
}

/// 不可破坏的挖掘时间。
pub const UNBREAKABLE: u32 = u32::MAX;

impl BlockDef {
    /// 实心不透明方块，六面同一纹理。
    pub fn solid(name: &str, texture: u16) -> Self {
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
    fn is_translucent(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.translucent)
    }
    fn is_waving(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.waving)
    }
    fn emission(&self, id: BlockId) -> u8 {
        self.def(id).map_or(0, |d| d.emission.min(15))
    }
    fn is_visible(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.visible)
    }
}

/// 默认注册表。创建时已含空气。
pub struct Registry {
    defs: Vec<BlockDef>,
    names: HashMap<String, BlockId>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    pub fn new() -> Self {
        let air = BlockDef {
            name: "base:air".into(),
            solid: false,
            opaque: false,
            visible: false,
            textures: [0; 6],
            liquid: false,
            break_ms: UNBREAKABLE,
            usable: false,
            translucent: false,
            waving: false,
            emission: 0,
        };
        let mut r = Self {
            defs: Vec::new(),
            names: HashMap::new(),
        };
        r.register(air).expect("空气必须能登记");
        r
    }

    /// 登记新方块。名称重复或编号用尽时返回错误。
    pub fn register(&mut self, def: BlockDef) -> Result<BlockId, String> {
        if self.names.contains_key(&def.name) {
            return Err(format!("方块名称重复：{}", def.name));
        }
        let id = u16::try_from(self.defs.len()).map_err(|_| "方块编号已用尽".to_string())?;
        let id = BlockId(id);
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
    fn len(&self) -> usize {
        self.defs.len()
    }
}
