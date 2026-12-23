//! 默认注册表。

use super::{BlockDef, BlockId, BlockRegistry, UNBREAKABLE, WHITE};
use crate::fluid_def::FluidKindDef;
use crate::state::{Aabb, Shape};
use std::collections::HashMap;

/// 默认注册表。创建时已含空气。
pub struct Registry {
    pub(crate) defs: Vec<BlockDef>,
    names: HashMap<String, BlockId>,
    pub(crate) fluid_kinds: Vec<FluidKindDef>,
    pub(crate) fluid_blocks: Vec<[BlockId; 8]>,
    pub(crate) shapes: HashMap<Vec<Aabb>, Shape>,
    coloured: bool,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    /// 创建注册表，已登记空气（编号 0）。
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

    /// 把名称满足 `wants` 的方块标为可右键使用。给“登记时还不知道有没有窗口”的装配层收尾用。
    pub fn mark_usable(&mut self, wants: impl Fn(&str) -> bool) {
        for def in self.defs.iter_mut().filter(|d| wants(&d.name)) {
            def.usable = true;
        }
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
