//! 无核心下落体：把失去支撑的方块簇直接搬进附着空间，交给物理刚体按重力下落。
use crate::catalog::Catalog;
use crate::fleet::{Berth, Fleet, State};
use crate::gather::{Stop, MOST};
use crate::ground::cell;
use crate::heading::{rest, Heading};
use crate::launch::bounds;
use mw_motion::{Pose, Quat};
use mw_space_store::{CarryError, SpaceKey, Spaces};
use mw_vehicle::{Grid, Refuse};
use mw_world::{BlockAccess, BlockId, BlockPos, World, AIR};
use std::collections::BTreeMap;

/// 同时存在的无核心下落体（含残骸）上限，超过时返回 [`Stop::Busy`] 由宿主逐格兜底。
pub const LOOSE_MOST: usize = 128;

impl Fleet {
    /// 把给定的方块簇搬进新的附着空间，生成无核心、初速度为零的刚体并归入 [`Self::wrecks`]。
    ///
    /// 跳过核心检查和 `gather` 的天然方块地面判定，供重力方块等真实下落使用。
    /// 刚体锁住转动、不自碎也不撞碎地形；停稳后由 [`Self::clear_wrecks`] 对齐放回世界，
    /// 放不下时拆成掉落物。
    ///
    /// # Errors
    ///
    /// 不能搬运的原因见 [`Stop`]，此时世界和空间没有改动。
    pub fn loose(
        &mut self,
        world: &mut World,
        spaces: &mut Spaces,
        catalog: &Catalog,
        cells: &[(BlockPos, BlockId)],
    ) -> Result<SpaceKey, Stop> {
        if cells.is_empty() {
            return Err(Stop::Empty);
        }
        let active = self.berths.values().filter(|b| b.core.is_none()).count();
        if active >= LOOSE_MOST {
            return Err(Stop::Busy);
        }
        // 先去重并校验数量上限，避免超大输入触发无效的世界查询。
        let mut unique: BTreeMap<BlockPos, BlockId> = BTreeMap::new();
        for &(p, block) in cells {
            if let Some(&prev) = unique.get(&p) {
                if prev != block {
                    return Err(Stop::OutOfRange);
                }
                continue;
            }
            if unique.len() >= MOST {
                return Err(Stop::TooMany);
            }
            unique.insert(p, block);
        }
        for (&p, &block) in &unique {
            let actual = world.block(p).ok_or(Stop::Unloaded(p))?;
            if actual == AIR || actual != block {
                return Err(Stop::OutOfRange);
            }
            if !world.may_edit(p) {
                return Err(Stop::Locked(p));
            }
            if catalog.cell(block).is_none() {
                return Err(Stop::OutOfRange);
            }
        }
        let Some((&anchor, _)) = unique.first_key_value() else {
            return Err(Stop::Empty);
        };
        let mut grid = Grid::new();
        for (&p, &block) in &unique {
            let Some(c) = catalog.cell(block) else {
                return Err(Stop::OutOfRange);
            };
            let at = [
                p.x.checked_sub(anchor.x).ok_or(Stop::OutOfRange)?,
                p.y.checked_sub(anchor.y).ok_or(Stop::OutOfRange)?,
                p.z.checked_sub(anchor.z).ok_or(Stop::OutOfRange)?,
            ];
            grid.set(at, c);
        }
        let pose = Pose {
            at: cell(anchor).map(f64::from),
            ..rest(Quat::IDENTITY)
        };
        // 先让物理点头，再动世界。
        let id = self
            .physics
            .add_loose(grid, &pose)
            .map_err(|e: Refuse| match e {
                Refuse::Empty => Stop::Empty,
                _ => Stop::OutOfRange,
            })?;
        let positions: Vec<BlockPos> = unique.keys().copied().collect();
        let (key, _) = match spaces.lift(world, &positions, anchor) {
            Ok(lifted) => lifted,
            Err(e) => {
                self.physics.remove(id);
                return Err(match e {
                    CarryError::Unloaded(p) => Stop::Unloaded(p),
                    CarryError::Refused(p) => Stop::Locked(p),
                    CarryError::Nothing => Stop::Empty,
                    _ => Stop::OutOfRange,
                });
            }
        };
        for p in &positions {
            self.physics.ground_changed(cell(*p));
        }
        self.berths.insert(
            key,
            Berth {
                state: State::Live(id),
                heading: Heading::North,
                core: None,
                loose: true,
                bounds: spaces.get(key).map_or(([0; 3], [0; 3]), bounds),
                before: pose,
            },
        );
        Ok(key)
    }
}
