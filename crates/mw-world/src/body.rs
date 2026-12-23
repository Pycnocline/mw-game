//! 占好几格的整机：一次放下，一起拆掉。
//!
//! 整机有一个主格，方块编号就是这个大件本身，物品、设置和存档都记在主格上。
//! 其余格子放共用的占位方块，编号里写着往哪边退几格能到主格，或到离主格更近的另一格占位；
//! 顺着退下去，从哪一格都能找回主格。整机因此可以很大，占位方块还是那几百种。
//! 占位方块不画出来，只参与碰撞、点选和挡水。空着的格子（拱门中间）不占，照常能放东西。
//!
//! 主格是 [`StateKind::Facing4`] 状态族，朝向变了，占的格子跟着转。
//! 世界里两边对不上时（爆炸炸掉一角、命令改了主格）由 [`mend`] 收拾。

use mw_coord::{coord, delta3, Coord};
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use crate::block::{BlockDef, BlockId, BlockRegistry, Registry, AIR};
use crate::coords::BlockPos;
use crate::state::StateKind;
use crate::world::{BlockAccess, World, WorldEvent};

/// 占位格一步最多水平退几格。
pub const REACH: i32 = 3;
/// 占位格一步最多往下退不到这么多格。
pub const HEIGHT: i32 = 4;
/// 整机最远的一格离主格几格，核对放置和拆除时按它取范围。
pub const SPAN: i32 = 32;
/// 从最远的占位格退回主格最多几步。
const HOPS: usize = 32;

/// 方块在整机里的角色。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// 主格。列出其余各格相对主格的偏移，已按朝向转好，升序。
    Home(Arc<[Cell]>),
    /// 占位格，值是它相对主格或前一格占位的偏移。
    Fill([i32; 3]),
}

/// 主格以外的一格。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    /// 相对主格的偏移。
    pub at: [i32; 3],
    /// 这一格放哪种占位方块，即 [`Body::Fill`] 的值。
    pub link: [i32; 3],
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

/// 一步能退的全部格数。
fn steps() -> impl Iterator<Item = [i32; 3]> {
    let across = || -REACH..=REACH;
    (0..HEIGHT)
        .flat_map(move |y| across().flat_map(move |z| across().map(move |x| [x, y, z])))
        .filter(|s| *s != [0; 3])
}

/// 给每一格找好退回主格的路：离主格近的直接退到主格，远的退到已经通了的那一格。
fn linked(cells: &[[i32; 3]]) -> Result<Vec<Cell>, [i32; 3]> {
    let mut left: BTreeSet<_> = cells.iter().copied().collect();
    left.remove(&[0; 3]);
    let mut out = Vec::with_capacity(left.len());
    let mut open = VecDeque::from([[0; 3]]);
    while let Some(from) = open.pop_front() {
        for link in steps() {
            let at = std::array::from_fn(|i| from[i] + link[i]);
            if left.remove(&at) {
                open.push_back(at);
                out.push(Cell { at, link });
            }
        }
    }
    out.sort_unstable();
    match left.first() {
        Some(bad) => Err(*bad),
        None => Ok(out),
    }
}

/// 占位方块的登记名。
pub fn fill_name([x, y, z]: [i32; 3]) -> String {
    format!("base:body_{}_{y}_{}", x + REACH, z + REACH)
}

impl Registry {
    /// 登记共用的占位方块。重复调用不再登记。
    pub fn register_fills(&mut self) -> Result<(), String> {
        for link in steps() {
            let name = fill_name(link);
            if self.lookup(&name).is_some() {
                continue;
            }
            self.register(BlockDef {
                opaque: false,
                visible: false,
                usable: true,
                body: Some(Body::Fill(link)),
                ..BlockDef::solid(&name, 0)
            })?;
        }
        Ok(())
    }

    /// 登记一台整机，四个朝向各一个编号，返回朝北的编号。`cells` 是朝北时主格以外要占的格子。
    /// 主格不挡邻面，也不挡光。
    pub fn register_body(&mut self, base: BlockDef, cells: &[[i32; 3]]) -> Result<BlockId, String> {
        let near = |c: &[i32; 3]| c.iter().all(|v| v.abs() <= SPAN);
        if let Some(bad) = cells.iter().find(|c| !near(c)) {
            return Err(format!("{} 占的格子 {bad:?} 离主格太远", base.name));
        }
        let cells = linked(cells)
            .map_err(|bad| format!("{} 占的格子 {bad:?} 和别的格子断开了", base.name))?;
        self.register_fills()?;
        let first = self.register_stateful(
            BlockDef {
                opaque: false,
                ..base
            },
            StateKind::Facing4,
        )?;
        for turn in 0..4u8 {
            let spin = |c: &Cell| Cell {
                at: turned(c.at, turn),
                link: turned(c.link, turn),
            };
            let mut cells: Vec<_> = cells.iter().map(spin).collect();
            cells.sort_unstable();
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
    (0..cells.len()).map(move |i| home.offset(cells[i].at))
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
        Body::Fill(link) => {
            let look = |p: [Coord; 3]| world.block(BlockPos::new(p[0], p[1], p[2]));
            let home = trace([at.x, at.y, at.z], *link, look, |b| reg.body(b).cloned())?;
            let home = BlockPos::new(home[0], home[1], home[2]);
            Some((home, world.block(home)?))
        }
    }
}

/// `at` 处放着（或刚拆掉）占位格 `link` 时，顺着退回它所属的主格。
/// 中途断了，或主格并不占着这一格时为空。
pub fn trace(
    at: [Coord; 3],
    link: [i32; 3],
    block: impl Fn([Coord; 3]) -> Option<BlockId>,
    body: impl Fn(BlockId) -> Option<Body>,
) -> Option<[Coord; 3]> {
    let back = |p: [Coord; 3], by: [i32; 3]| -> Option<[Coord; 3]> {
        let step = |i: usize| p[i].checked_sub(coord(by[i]));
        Some([step(0)?, step(1)?, step(2)?])
    };
    let mut home = back(at, link)?;
    for _ in 0..HOPS {
        match body(block(home)?)? {
            Body::Fill(next) => home = back(home, next)?,
            Body::Home(cells) => {
                let at = delta3(at, home);
                return holds(&cells, Cell { at, link }).then_some(home);
            }
        }
    }
    None
}

fn holds(cells: &[Cell], cell: Cell) -> bool {
    cells.binary_search(&cell).is_ok()
}

/// 退法是 `link` 的占位方块。
pub fn fill_block(reg: &dyn BlockRegistry, link: [i32; 3]) -> Option<BlockId> {
    in_reach(link)
        .then(|| reg.lookup(&fill_name(link)))
        .flatten()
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
                for cell in cells.iter() {
                    clear_fill(world, reg, pos, *cell);
                }
            }
            Some(Body::Fill(link)) if old != new && world.block(pos) != Some(old) => {
                let look = |p: [Coord; 3]| world.block(BlockPos::new(p[0], p[1], p[2]));
                let home = trace([pos.x, pos.y, pos.z], *link, look, |b| reg.body(b).cloned());
                let home = home.map(|h| BlockPos::new(h[0], h[1], h[2]));
                if let Some((home, block)) = home.and_then(|h| Some((h, world.block(h)?))) {
                    world.set_block_with(home, AIR, reg);
                    fallen.push((home, block));
                }
            }
            _ => {}
        }
        if let Some(Body::Home(cells)) = reg.body(new).filter(|_| world.block(pos) == Some(new)) {
            for cell in cells.iter() {
                let at = pos.offset(cell.at);
                let Some(fill) = fill_block(reg, cell.link) else {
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

fn clear_fill(world: &mut World, reg: &dyn BlockRegistry, home: BlockPos, cell: Cell) {
    let at = home.offset(cell.at);
    let ours = |b: BlockId| reg.body(b) == Some(&Body::Fill(cell.link));
    // 主格可能只是换成了同样占着这一格的另一台。
    let kept = world.block(home).and_then(|b| reg.body(b));
    let kept = matches!(kept, Some(Body::Home(cells)) if holds(cells, cell));
    if !kept && world.block(at).is_some_and(ours) {
        world.set_block_with(at, AIR, reg);
    }
}
