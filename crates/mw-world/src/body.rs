//! 占好几格的整机：一次放下，一起拆掉。
//!
//! 整机有一个主格，方块编号就是这个大件本身，物品、设置和存档都记在主格上。
//! 其余格子放共用的占位方块，编号里写着它离主格多远，从哪一格都能找回主格。
//! 占位方块不画出来，只参与碰撞、点选和挡水。空着的格子（拱门中间）不占，照常能放东西。
//!
//! 主格是 [`StateKind::Facing4`] 状态族，朝向变了，占的格子跟着转。
//! 世界里两边对不上时（爆炸炸掉一角、命令改了主格）由 [`mend`] 收拾。

use std::sync::Arc;

use crate::block::{BlockDef, BlockId, BlockRegistry, Registry, AIR};
use crate::coords::BlockPos;
use crate::state::StateKind;
use crate::world::{BlockAccess, World, WorldEvent};

/// 占位格离主格的最远水平距离。
pub const REACH: i32 = 3;
/// 整机最高几格。
pub const HEIGHT: i32 = 4;

/// 方块在整机里的角色。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// 主格。列出其余各格相对主格的偏移，已按朝向转好，升序。
    Home(Arc<[[i32; 3]]>),
    /// 占位格，值是它相对主格的偏移。
    Fill([i32; 3]),
}

/// 把朝北时的偏移转到第 `turn` 个朝向（0 北、1 东、2 南、3 西）。
pub fn turned([x, y, z]: [i32; 3], turn: u8) -> [i32; 3] {
    match turn % 4 {
        0 => [x, y, z],
        1 => [-z, y, x],
        2 => [-x, y, -z],
        _ => [z, y, -x],
    }
}

fn in_reach([x, y, z]: [i32; 3]) -> bool {
    x.abs() <= REACH && z.abs() <= REACH && (0..HEIGHT).contains(&y) && [x, y, z] != [0; 3]
}

/// 占位方块的登记名。
pub fn fill_name([x, y, z]: [i32; 3]) -> String {
    format!("base:body_{}_{y}_{}", x + REACH, z + REACH)
}

impl Registry {
    /// 登记共用的占位方块。重复调用不再登记。
    pub fn register_fills(&mut self) -> Result<(), String> {
        for y in 0..HEIGHT {
            for z in -REACH..=REACH {
                for x in -REACH..=REACH {
                    let at = [x, y, z];
                    let name = fill_name(at);
                    if !in_reach(at) || self.lookup(&name).is_some() {
                        continue;
                    }
                    self.register(BlockDef {
                        opaque: false,
                        visible: false,
                        usable: true,
                        body: Some(Body::Fill(at)),
                        ..BlockDef::solid(&name, 0)
                    })?;
                }
            }
        }
        Ok(())
    }

    /// 登记一台整机，四个朝向各一个编号，返回朝北的编号。`cells` 是朝北时主格以外要占的格子。
    /// 主格不挡邻面，也不挡光。
    pub fn register_body(&mut self, base: BlockDef, cells: &[[i32; 3]]) -> Result<BlockId, String> {
        if let Some(bad) = cells.iter().find(|c| !in_reach(**c)) {
            return Err(format!("{} 占的格子 {bad:?} 超出范围", base.name));
        }
        self.register_fills()?;
        let first = self.register_stateful(
            BlockDef {
                opaque: false,
                ..base
            },
            StateKind::Facing4,
        )?;
        for turn in 0..4u8 {
            let mut cells: Vec<_> = cells.iter().map(|c| turned(*c, turn)).collect();
            cells.sort_unstable();
            cells.dedup();
            let def = &mut self.defs[first.0 as usize + usize::from(turn)];
            def.body = Some(Body::Home(cells.into()));
        }
        Ok(first)
    }
}

/// 主格 `home` 放着 `block` 时整机其余各格的位置。不是整机主格时为空。
pub fn cells_of(
    reg: &dyn BlockRegistry,
    home: BlockPos,
    block: BlockId,
) -> impl Iterator<Item = BlockPos> {
    let cells = match reg.body(block) {
        Some(Body::Home(cells)) => cells.clone(),
        _ => Arc::from([]),
    };
    (0..cells.len()).map(move |i| home.offset(cells[i]))
}

/// `at` 那一格属于哪台整机：返回主格的位置和方块。单格方块、孤立的占位格都返回 `None`。
pub fn home_of(
    world: &dyn BlockAccess,
    reg: &dyn BlockRegistry,
    at: BlockPos,
) -> Option<(BlockPos, BlockId)> {
    let block = world.block(at)?;
    match reg.body(block)? {
        Body::Home(_) => Some((at, block)),
        Body::Fill(off) => {
            let home = at.offset(off.map(|v| -v));
            let block = world.block(home)?;
            holds(reg, block, off).then_some((home, block))
        }
    }
}

fn holds(reg: &dyn BlockRegistry, home: BlockId, off: &[i32; 3]) -> bool {
    matches!(reg.body(home), Some(Body::Home(cells)) if cells.binary_search(off).is_ok())
}

/// 偏移 `off` 处该放的占位方块。
pub fn fill_block(reg: &dyn BlockRegistry, off: [i32; 3]) -> Option<BlockId> {
    in_reach(off).then(|| reg.lookup(&fill_name(off))).flatten()
}

/// 放得下新方块的格子：空气，或者会被直接替换的草丛之类。
fn free(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    id == AIR || (!reg.is_solid(id) && !reg.is_liquid(id))
}

/// 按世界事件让主格和占位格重新对上，返回因此整台倒掉的主格。
///
/// - 主格没了或转了向：清掉它原来的占位格。
/// - 新来的主格：空着的格子补上占位，被别的东西占着的不动。蓝图和命令因此只需放主格。
/// - 占位格没了：整台拆掉。
pub fn mend(
    world: &mut World,
    reg: &dyn BlockRegistry,
    events: &[WorldEvent],
) -> Vec<(BlockPos, BlockId)> {
    let mut fallen = Vec::new();
    for event in events {
        let WorldEvent::BlockChanged { pos, old, new } = *event else {
            continue;
        };
        match reg.body(old) {
            Some(Body::Home(cells)) if reg.body(new) != reg.body(old) => {
                for off in cells.iter() {
                    clear_fill(world, reg, pos, *off);
                }
            }
            Some(Body::Fill(off)) if old != new && world.block(pos) != Some(old) => {
                let home = pos.offset(off.map(|v| -v));
                if let Some(block) = world.block(home).filter(|b| holds(reg, *b, off)) {
                    world.set_block_with(home, AIR, reg);
                    fallen.push((home, block));
                }
            }
            _ => {}
        }
        if let Some(Body::Home(cells)) = reg.body(new).filter(|_| world.block(pos) == Some(new)) {
            for off in cells.iter() {
                let at = pos.offset(*off);
                let Some(fill) = fill_block(reg, *off) else {
                    continue;
                };
                if world.block(at).is_some_and(|b| free(reg, b)) {
                    world.set_block_with(at, fill, reg);
                }
            }
        }
    }
    fallen
}

fn clear_fill(world: &mut World, reg: &dyn BlockRegistry, home: BlockPos, off: [i32; 3]) {
    let at = home.offset(off);
    let ours = |b: BlockId| reg.body(b) == Some(&Body::Fill(off));
    // 主格可能只是换成了同样占着这一格的另一台。
    let kept = world.block(home).is_some_and(|b| holds(reg, b, &off));
    if !kept && world.block(at).is_some_and(ours) {
        world.set_block_with(at, AIR, reg);
    }
}
