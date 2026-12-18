//! 区域封存：把一块立方区域里的方块整体收进一个封存件，之后在别处放回。
//!
//! 方块按名称记，换了方块表也不会错位。封存和放回都是整体成败：任何一格不满足条件
//! 就一格都不动，并说清是哪一格、为什么。

use std::collections::BTreeMap;

use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, AIR, UNBREAKABLE};

/// 区域封存盘的边长：1 至 3 级。
pub fn edge_of(tier: u8) -> Option<u32> {
    match tier {
        1 => Some(4),
        2 => Some(10),
        3 => Some(24),
        _ => None,
    }
}

/// 封存失败或放回失败的原因，带第一处出问题的位置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpatialError {
    NoSuchTier,
    /// 区域里有还没加载的区块。
    NotLoaded(BlockPos),
    /// 区域里没有任何方块。
    Empty,
    /// 这个方块不能封存：不可破坏、流体，或调用方禁止（带有自己状态的设备）。
    Forbidden(BlockPos),
    /// 放回的位置被占了。
    Occupied(BlockPos),
}

/// 封存下来的一块区域。格子按 x、y、z 顺序排，0 是空气，其余是 `names` 的序号加一。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capsule {
    pub edge: u32,
    pub names: Vec<String>,
    pub cells: Vec<u16>,
}

fn at(edge: u32, x: u32, y: u32, z: u32) -> usize {
    ((x * edge + y) * edge + z) as usize
}

impl Capsule {
    /// 封存的非空气方块数。
    pub fn blocks(&self) -> usize {
        self.cells.iter().filter(|&&c| c != 0).count()
    }

    /// 封存 `origin` 起、边长为 `tier` 对应值的区域，收走的方块从世界里清掉。
    /// `forbid` 说哪些方块不能封存。
    pub fn seal(
        world: &mut World,
        reg: &dyn BlockRegistry,
        origin: BlockPos,
        tier: u8,
        forbid: &dyn Fn(BlockId) -> bool,
    ) -> Result<Capsule, SpatialError> {
        let edge = edge_of(tier).ok_or(SpatialError::NoSuchTier)?;
        let mut names: Vec<String> = Vec::new();
        let mut index: BTreeMap<BlockId, u16> = BTreeMap::new();
        let mut cells = vec![0u16; (edge * edge * edge) as usize];
        for x in 0..edge {
            for y in 0..edge {
                for z in 0..edge {
                    let pos = origin.offset([x as i32, y as i32, z as i32]);
                    let id = world.block(pos).ok_or(SpatialError::NotLoaded(pos))?;
                    if id == AIR {
                        continue;
                    }
                    let def = reg.def(id).ok_or(SpatialError::Forbidden(pos))?;
                    if def.liquid || reg.break_ms(id) == UNBREAKABLE || forbid(id) {
                        return Err(SpatialError::Forbidden(pos));
                    }
                    let n = *index.entry(id).or_insert_with(|| {
                        names.push(def.name.clone());
                        names.len() as u16
                    });
                    cells[at(edge, x, y, z)] = n;
                }
            }
        }
        if names.is_empty() {
            return Err(SpatialError::Empty);
        }
        for x in 0..edge {
            for y in 0..edge {
                for z in 0..edge {
                    if cells[at(edge, x, y, z)] != 0 {
                        let pos = origin.offset([x as i32, y as i32, z as i32]);
                        world.set_block(pos, AIR);
                    }
                }
            }
        }
        Ok(Capsule { edge, names, cells })
    }

    /// 在 `origin` 起的区域放回。目标格必须已加载、是空气；名称在方块表里查不到的方块跳过，
    /// 返回跳过的个数。
    pub fn unseal(
        &self,
        world: &mut World,
        reg: &dyn BlockRegistry,
        origin: BlockPos,
    ) -> Result<usize, SpatialError> {
        let ids: Vec<Option<BlockId>> = self.names.iter().map(|n| reg.lookup(n)).collect();
        let e = self.edge;
        let pos_of = |x: u32, y: u32, z: u32| origin.offset([x as i32, y as i32, z as i32]);
        for x in 0..e {
            for y in 0..e {
                for z in 0..e {
                    let p = pos_of(x, y, z);
                    if self.cells[at(e, x, y, z)] == 0 {
                        continue;
                    }
                    match world.block(p) {
                        None => return Err(SpatialError::NotLoaded(p)),
                        Some(AIR) => {}
                        Some(_) => return Err(SpatialError::Occupied(p)),
                    }
                }
            }
        }
        let mut skipped = 0;
        for x in 0..e {
            for y in 0..e {
                for z in 0..e {
                    let c = self.cells[at(e, x, y, z)];
                    if c == 0 {
                        continue;
                    }
                    match ids[usize::from(c) - 1] {
                        Some(id) => {
                            world.set_block(pos_of(x, y, z), id);
                        }
                        None => skipped += 1,
                    }
                }
            }
        }
        Ok(skipped)
    }
}
