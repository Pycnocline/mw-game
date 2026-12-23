//! 方块在载具上是什么：多重、多耐撞、是哪种部件，能不能被带走。
mod patch;

use crate::heading::Heading;
use mw_vehicle::{Cell, Part};
use mw_world::body::{fill_block, Body};
use mw_world::mount::support_face;
use mw_world::{BlockDef, BlockId, BlockRegistry, StateKind, ToolKind, AIR, UNBREAKABLE};
use std::collections::BTreeMap;

/// 载具核心，右键它出发和驾驶。
pub const CORE: &str = "base:vehicle_core";
/// 车轮。
pub const WHEEL: &str = "base:vehicle_wheel";
/// 发动机。
pub const ENGINE: &str = "base:vehicle_engine";
/// 电动机，要供电。
pub const MOTOR: &str = "base:vehicle_motor";
/// 推进桨，朝车头方向推。
pub const PROPELLER: &str = "base:vehicle_propeller";
/// 升力桨，往上推。
pub const ROTOR: &str = "base:vehicle_rotor";
/// 机翼。
pub const WING: &str = "base:vehicle_wing";
/// 舵。
pub const FIN: &str = "base:vehicle_fin";
/// 气囊布。
pub const ENVELOPE: &str = "base:vehicle_envelope";
/// 加热器。
pub const BURNER: &str = "base:vehicle_burner";
/// 陀螺仪。
pub const GYRO: &str = "base:vehicle_gyro";

/// 载具坐标里“上”和“前”在 `mw_vehicle::DIRS` 里的次序。
const UP: u8 = 2;
const AHEAD: u8 = 5;

/// 部件的质量和耐撞，数值与原型一致。
const PARTS: [(&str, Cell); 11] = [
    (CORE, Cell::block(0.5, 96.0)),
    (WHEEL, Cell::part(0.6, 96.0, Part::Wheel)),
    (ENGINE, Cell::part(1.5, 96.0, Part::Engine)),
    (MOTOR, Cell::part(1.2, 96.0, Part::Motor)),
    (PROPELLER, Cell::part(0.3, 32.0, Part::Propeller(AHEAD))),
    (ROTOR, Cell::part(0.3, 32.0, Part::Propeller(UP))),
    (WING, Cell::part(0.07, 22.4, Part::Wing)),
    (FIN, Cell::part(0.07, 22.4, Part::Fin)),
    (ENVELOPE, Cell::part(0.04, 14.4, Part::Envelope)),
    (BURNER, Cell::part(0.8, 96.0, Part::Burner)),
    (GYRO, Cell::part(1.0, 112.0, Part::Gyro)),
];

/// 每种方块的载具属性，进游戏时算一次。
pub struct Catalog {
    cells: Vec<Option<Cell>>,
    solid: Vec<bool>,
    liquid: Vec<bool>,
    tough: Vec<f32>,
    core: Vec<bool>,
    /// 每种部件的全部朝向。
    parts: BTreeMap<BlockId, &'static str>,
    /// 天然地形。
    wild: Vec<bool>,
    /// 靠着哪一侧的邻格站住；自己站得住的为空。
    leans: Vec<Option<[i32; 3]>>,
    /// 有朝向的方块各转几个直角以后是哪一种，次序同 [`Heading::ALL`]。
    turned: BTreeMap<BlockId, [BlockId; 4]>,
    ahead: BTreeMap<BlockId, Heading>,
}

impl Catalog {
    /// 读方块表。`natural` 说明哪些是天然地形：连成大片的是地面，零星几块才算载具上的。
    #[must_use]
    pub fn read(
        registry: &dyn BlockRegistry,
        blocks: usize,
        natural: impl Fn(BlockId) -> bool,
    ) -> Self {
        let ids = || (0..blocks as u32).map(BlockId);
        let is_core = |id| {
            registry
                .def(id)
                .is_some_and(|d| family(registry, d) == CORE)
        };
        let part = |id| {
            let name = family(registry, registry.def(id)?);
            let (part, _) = PARTS.iter().find(|(part, _)| *part == name)?;
            Some((id, *part))
        };
        Self {
            cells: ids().map(|id| cell(registry, id)).collect(),
            wild: ids().map(natural).collect(),
            leans: ids().map(|id| leans(registry, id)).collect(),
            solid: ids().map(|id| registry.is_solid(id)).collect(),
            liquid: ids().map(|id| registry.is_liquid(id)).collect(),
            tough: ids().map(|id| toughness(registry, id)).collect(),
            core: ids().map(is_core).collect(),
            parts: ids().filter_map(part).collect(),
            turned: ids()
                .filter_map(|id| Some((id, turned(registry, id)?)))
                .collect(),
            ahead: ids()
                .filter(|id| is_core(*id))
                .filter_map(|id| Some((id, ahead(registry, id)?)))
                .collect(),
        }
    }

    /// 换一套方块编号。`names[i]` 是新编号 `i` 在本表里的编号，本表没有的填 `None`：
    /// 它们带不走，当实心，撞不坏。存档里的编号和登记表不同时用。
    #[must_use]
    pub fn renumbered(&self, names: &[Option<BlockId>]) -> Self {
        let mut back = BTreeMap::new();
        for (i, old) in names.iter().enumerate() {
            if let Some(old) = old {
                back.entry(*old).or_insert(BlockId(i as u32));
            }
        }
        let each = || names.iter().copied();
        let known = |id: BlockId| back.get(&id).copied();
        Self {
            cells: each().map(|b| self.cell(b?)).collect(),
            solid: each().map(|b| b.is_none_or(|b| self.solid(b))).collect(),
            liquid: each().map(|b| b.is_some_and(|b| self.liquid(b))).collect(),
            tough: each()
                .map(|b| b.map_or(f32::MAX, |b| self.toughness(b)))
                .collect(),
            wild: each().map(|b| b.is_none_or(|b| self.wild(b))).collect(),
            leans: each().map(|b| self.leans(b?)).collect(),
            core: each().map(|b| b.is_some_and(|b| self.is_core(b))).collect(),
            parts: self
                .parts
                .iter()
                .filter_map(|(id, name)| Some((known(*id)?, *name)))
                .collect(),
            turned: self
                .turned
                .iter()
                .filter_map(|(id, all)| {
                    let id = known(*id)?;
                    Some((id, all.map(|b| known(b).unwrap_or(id))))
                })
                .collect(),
            ahead: self
                .ahead
                .iter()
                .filter_map(|(id, way)| Some((known(*id)?, *way)))
                .collect(),
        }
    }

    /// 这种方块在载具上的样子；不能被带走的返回 `None`。
    #[must_use]
    pub fn cell(&self, id: BlockId) -> Option<Cell> {
        self.cells.get(id.0 as usize).copied().flatten()
    }

    /// 是不是载具核心。
    #[must_use]
    pub fn is_core(&self, id: BlockId) -> bool {
        self.core.get(id.0 as usize).copied().unwrap_or(false)
    }

    /// 是不是名叫 `name` 的部件，朝哪边都算。
    #[must_use]
    pub fn is(&self, id: BlockId, name: &str) -> bool {
        self.parts.get(&id).is_some_and(|n| *n == name)
    }

    /// 是不是天然地形。
    pub(crate) fn wild(&self, id: BlockId) -> bool {
        self.wild.get(id.0 as usize).copied().unwrap_or(true)
    }

    /// 门、火把这类要靠着哪一侧的邻格；自己站得住的返回 `None`。
    pub(crate) fn leans(&self, id: BlockId) -> Option<[i32; 3]> {
        self.leans.get(id.0 as usize).copied().flatten()
    }

    /// 核心朝着哪边开。椅背在放它的人那一侧，所以是放下时人看的方向。
    #[must_use]
    pub fn ahead(&self, core: BlockId) -> Heading {
        self.ahead.get(&core).copied().unwrap_or_default()
    }

    /// 跟着载具转过直角以后的方块，楼梯和座椅的朝向才对得上。
    pub(crate) fn turned(&self, id: BlockId, by: Heading) -> BlockId {
        self.turned
            .get(&id)
            .map_or(id, |all| all[usize::from(by.code())])
    }

    pub(crate) fn solid(&self, id: BlockId) -> bool {
        self.solid.get(id.0 as usize).copied().unwrap_or(true)
    }

    pub(crate) fn liquid(&self, id: BlockId) -> bool {
        self.liquid.get(id.0 as usize).copied().unwrap_or(false)
    }

    pub(crate) fn toughness(&self, id: BlockId) -> f32 {
        self.tough.get(id.0 as usize).copied().unwrap_or(f32::MAX)
    }
}

/// 方块的名字；有朝向的取整族的名字。
fn family<'a>(registry: &'a dyn BlockRegistry, d: &'a BlockDef) -> &'a str {
    let first = d.state.and_then(|s| registry.def(s.first));
    first.map_or(&d.name, |f| &f.name)
}

fn ahead(registry: &dyn BlockRegistry, id: BlockId) -> Option<Heading> {
    let first = registry.def(id)?.state?.first;
    let facing = id.0.checked_sub(first.0)? as usize;
    // 正面朝着放它的人，车头在正面的反方向。
    Heading::ALL.get((facing + 2) % 4).copied()
}

/// 编号里的朝向次序是北、东、南、西，与 [`Heading::ALL`] 相同。
fn turned(registry: &dyn BlockRegistry, id: BlockId) -> Option<[BlockId; 4]> {
    if let Some(Body::Fill(link)) = registry.body(id) {
        // 整机的占位格记着往哪边找主格，也要跟着转。
        let turn = |by: u8| mw_world::body::turned(*link, (4 - by) % 4);
        let all = [0, 1, 2, 3].map(|by| fill_block(registry, turn(by)).unwrap_or(id));
        return (all != [id; 4]).then_some(all);
    }
    let state = registry.def(id)?.state?;
    let now = u8::try_from(id.0.checked_sub(state.first.0)?).ok()?;
    let turn = |by: u8| match state.kind {
        StateKind::Facing4 | StateKind::Facing6 | StateKind::Mounted if now < 4 => {
            (now + 4 - by) % 4
        }
        StateKind::Stairs => now / 4 * 4 + (now % 4 + 4 - by) % 4,
        StateKind::Axis if by % 2 == 1 && now > 0 => 3 - now,
        _ => now,
    };
    let all = [0, 1, 2, 3].map(|by| registry.variant(state.first, turn(by)).unwrap_or(id));
    (all != [id; 4]).then_some(all)
}

fn leans(registry: &dyn BlockRegistry, id: BlockId) -> Option<[i32; 3]> {
    let needs = registry.def(id)?.needs_support;
    needs.then(|| support_face(registry, id).normal())
}

fn toughness(registry: &dyn BlockRegistry, id: BlockId) -> f32 {
    let Some(d) = registry.def(id) else {
        return f32::MAX;
    };
    match d.harvest.map(|h| h.kind) {
        _ if d.break_ms == UNBREAKABLE => f32::MAX,
        _ if d.translucent => 12.0,
        Some(ToolKind::Pickaxe) => 90.0,
        Some(ToolKind::Axe) => 48.0,
        Some(ToolKind::Shovel) => 30.0,
        // 布、树叶这类。
        Some(ToolKind::Shears) => 12.0,
        None => 40.0,
    }
}

fn cell(registry: &dyn BlockRegistry, id: BlockId) -> Option<Cell> {
    let d = registry.def(id).filter(|_| id != AIR)?;
    let name = family(registry, d);
    if let Some((_, c)) = PARTS.iter().find(|(part, _)| *part == name) {
        return Some(*c);
    }
    // 流动的和挖不动的都留在原地。
    if d.liquid || d.fluid.is_some() || d.break_ms == UNBREAKABLE {
        return None;
    }
    let mass = match d.harvest.map(|h| h.kind) {
        _ if !d.solid => 0.05,
        _ if d.translucent => 0.6,
        Some(ToolKind::Pickaxe) => 1.6,
        Some(ToolKind::Shovel) => 1.2,
        Some(ToolKind::Shears) => 0.2,
        Some(ToolKind::Axe) | None => 0.5,
    };
    let mut c = Cell::block(mass, toughness(registry, id));
    c.solid = d.solid;
    Some(c)
}
