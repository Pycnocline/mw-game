//! 成批搬运：从世界搬进新空间、从空间搬回世界、把一个空间拆成两个。
use crate::space::{in_limit, Space};
use crate::spaces::{SpaceKey, Spaces};
use mw_world::{coord, BlockAccess, BlockId, BlockPos, Coord, World, AIR};
use std::fmt;

/// 一格的归属：主世界，或某个空间。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    /// 主世界的一格。
    World(BlockPos),
    /// 某个空间里的一格。
    Space(SpaceKey, BlockPos),
}

/// 一格方块搬了家。持有箱子、机器内容的系统照此改位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// 原来在哪。
    pub from: Place,
    /// 现在在哪。
    pub to: Place,
    /// 搬的是什么方块。
    pub block: BlockId,
}

/// 搬不成的原因。此时世界和空间都没有改动。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarryError {
    /// 没有可搬的方块。
    Nothing,
    /// 空间不存在。
    NoSpace,
    /// 首尾相接的空间摊平后不是真实形状，不能搬回世界，也不能拆。
    Wrapped,
    /// 世界的这一格还没加载。
    Unloaded(BlockPos),
    /// 这一格不许改，例如上锁的容器。
    Refused(BlockPos),
    /// 世界的这一格已经有东西。
    Occupied(BlockPos),
    /// 搬过去会超出坐标范围。
    OutOfRange(BlockPos),
}

impl fmt::Display for CarryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = |p: &BlockPos| format!("（{}，{}，{}）", p.x, p.y, p.z);
        match self {
            Self::Nothing => f.write_str("没有可搬的方块"),
            Self::NoSpace => f.write_str("空间不存在"),
            Self::Wrapped => f.write_str("首尾相接的空间不能搬回世界或拆开"),
            Self::Unloaded(p) => write!(f, "{}还没加载", at(p)),
            Self::Refused(p) => write!(f, "{}的方块不许改动", at(p)),
            Self::Occupied(p) => write!(f, "{}已经有东西", at(p)),
            Self::OutOfRange(p) => write!(f, "{}搬过去会超出范围", at(p)),
        }
    }
}

impl std::error::Error for CarryError {}

/// 一格要搬的内容。断面掩码跟着方块走，否则线缆会重新连上。
#[derive(Clone, Copy)]
struct Load {
    from: BlockPos,
    to: BlockPos,
    block: BlockId,
    cut: u8,
}

impl Spaces {
    /// 把世界里的一批方块搬进一个新空间，`origin` 那一格成为空间的原点。
    ///
    /// 重复的坐标和空气会跳过。
    ///
    /// # Errors
    ///
    /// 有一格搬不了就全部不搬，原因见 [`CarryError`]。
    pub fn lift(
        &mut self,
        world: &mut World,
        cells: &[BlockPos],
        origin: BlockPos,
    ) -> Result<(SpaceKey, Vec<Moved>), CarryError> {
        let mut loads = Vec::new();
        for from in sorted(cells) {
            let block = world.block(from).ok_or(CarryError::Unloaded(from))?;
            if block != AIR {
                let to = shift(from, origin, -1).ok_or(CarryError::OutOfRange(from))?;
                if !world.may_edit(from) {
                    return Err(CarryError::Refused(from));
                }
                let cut = world.cut_faces(from);
                loads.push(Load {
                    from,
                    to,
                    block,
                    cut,
                });
            }
        }
        if loads.is_empty() {
            return Err(CarryError::Nothing);
        }
        // 每一格都已确认能改，下面不会中途失败。
        for l in &loads {
            world.set_block(l.from, AIR);
        }
        let key = self.create(None);
        if let Some(space) = self.get_mut(key) {
            fill(space, &loads);
        }
        Ok((key, moved(&loads, Place::World, |p| Place::Space(key, p))))
    }

    /// 把整个空间搬回世界并删掉它，空间原点落在 `origin`。只平移，不旋转。
    ///
    /// `free` 说明世界里哪些方块可以被盖掉，通常是空气和液体。
    ///
    /// # Errors
    ///
    /// 有一格放不下就全部不搬，原因见 [`CarryError`]。
    pub fn land(
        &mut self,
        world: &mut World,
        key: SpaceKey,
        origin: BlockPos,
        free: impl Fn(BlockId) -> bool,
    ) -> Result<(Space, Vec<Moved>), CarryError> {
        let loads = {
            let space = self.straight(key)?;
            let mut loads = Vec::new();
            for (from, block) in space.cells() {
                let to = shift(from, origin, 1).ok_or(CarryError::OutOfRange(from))?;
                let there = world.block(to).ok_or(CarryError::Unloaded(to))?;
                if !free(there) {
                    return Err(CarryError::Occupied(to));
                }
                if there != AIR && !world.may_edit(to) {
                    return Err(CarryError::Refused(to));
                }
                let cut = space.world.cut_faces(from);
                loads.push(Load {
                    from,
                    to,
                    block,
                    cut,
                });
            }
            loads
        };
        let space = self.remove(key).ok_or(CarryError::NoSpace)?;
        for l in &loads {
            world.set_block(l.to, l.block);
            world.set_cut(l.to, l.cut);
        }
        let list = moved(&loads, |p| Place::Space(key, p), Place::World);
        Ok((space, list))
    }

    /// 把空间里的一批方块分到一个新空间，格子坐标不变。撞断时用。
    ///
    /// 附加数据不复制，新空间的由调用方写。剩下的部分是空的时，原空间仍然保留。
    ///
    /// # Errors
    ///
    /// 原因见 [`CarryError`]。
    pub fn split(
        &mut self,
        key: SpaceKey,
        cells: &[BlockPos],
    ) -> Result<(SpaceKey, Vec<Moved>), CarryError> {
        let space = self.straight(key)?;
        let loads: Vec<Load> = sorted(cells)
            .into_iter()
            .map(|p| Load {
                from: p,
                to: p,
                block: space.get(p),
                cut: space.world.cut_faces(p),
            })
            .filter(|l| l.block != AIR)
            .collect();
        if loads.is_empty() {
            return Err(CarryError::Nothing);
        }
        if let Some(space) = self.get_mut(key) {
            for l in &loads {
                space.set(l.from, AIR);
            }
        }
        let new = self.create(None);
        if let Some(space) = self.get_mut(new) {
            fill(space, &loads);
        }
        let list = moved(&loads, |p| Place::Space(key, p), |p| Place::Space(new, p));
        Ok((new, list))
    }

    fn straight(&self, key: SpaceKey) -> Result<&Space, CarryError> {
        let space = self.get(key).ok_or(CarryError::NoSpace)?;
        match space.wrap() {
            Some(_) => Err(CarryError::Wrapped),
            None => Ok(space),
        }
    }
}

fn sorted(cells: &[BlockPos]) -> Vec<BlockPos> {
    let mut cells = cells.to_vec();
    cells.sort_unstable();
    cells.dedup();
    cells
}

/// 平移一格。算溢出或超出空间范围时返回 `None`。
fn shift(p: BlockPos, by: BlockPos, sign: i32) -> Option<BlockPos> {
    let add = |a: Coord, b: Coord| a.checked_add(b.checked_mul(coord(sign))?);
    let to = BlockPos::new(add(p.x, by.x)?, add(p.y, by.y)?, add(p.z, by.z)?);
    // 搬进空间时落点要在范围内；搬回世界时落点不受空间范围限制。
    (sign > 0 || in_limit(to)).then_some(to)
}

fn fill(space: &mut Space, loads: &[Load]) {
    for l in loads {
        space.set(l.to, l.block);
        space.world.set_cut(l.to, l.cut);
    }
}

fn moved(
    loads: &[Load],
    from: impl Fn(BlockPos) -> Place,
    to: impl Fn(BlockPos) -> Place,
) -> Vec<Moved> {
    let one = |l: &Load| Moved {
        from: from(l.from),
        to: to(l.to),
        block: l.block,
    };
    loads.iter().map(one).collect()
}
