//! 出发：方块搬进空间，物理接手。
use crate::catalog::Catalog;
use crate::fleet::{Berth, Fleet, State};
use crate::gather::{gather, Stop};
use crate::ground::cell;
use crate::heading::{rest, Heading};
use mw_motion::{Pose, Quat};
use mw_space_store::{CarryError, Moved, Space, SpaceKey, Spaces};
use mw_vehicle::{Cell3, Grid, Refuse};
use mw_world::{BlockId, BlockPos, World};

impl Fleet {
    /// 把和 `core` 连着的方块变成一辆载具，车头朝 `heading`。
    ///
    /// `holds` 说明哪些格子里有带不走的内容。返回编号和搬运清单，有内容的方块照清单改位置。
    ///
    /// # Errors
    ///
    /// 不能出发的原因见 [`Stop`]，此时世界没有改动。
    pub fn launch(
        &mut self,
        world: &mut World,
        spaces: &mut Spaces,
        catalog: &Catalog,
        (core, heading): (BlockPos, Heading),
        holds: &dyn Fn(BlockPos, BlockId) -> bool,
    ) -> Result<(SpaceKey, Vec<Moved>), Stop> {
        let cells = gather(&*world, catalog, core, holds)?;
        let mut grid = Grid::new();
        for p in &cells {
            let block = world.block_or_air(*p);
            if let Some(c) = catalog.cell(block) {
                let at = [p.x - core.x, p.y - core.y, p.z - core.z];
                grid.set(heading.turn(at), c);
            }
        }
        let pose = Pose {
            at: cell(core).map(f64::from),
            ..rest(Quat::IDENTITY)
        };
        // 先让物理点头，再动世界。
        let id = self
            .physics
            .add(grid, &heading.to_grid(&pose))
            .map_err(|e: Refuse| match e {
                Refuse::Empty => Stop::NoCore,
                _ => Stop::OutOfRange,
            })?;
        let (key, moved) = match spaces.lift(world, &cells, core) {
            Ok(lifted) => lifted,
            Err(e) => {
                self.physics.remove(id);
                return Err(match e {
                    CarryError::Unloaded(p) => Stop::Unloaded(p),
                    CarryError::Refused(p) => Stop::Locked(p),
                    _ => Stop::OutOfRange,
                });
            }
        };
        for p in &cells {
            self.physics.ground_changed(cell(*p));
        }
        self.berths.insert(
            key,
            Berth {
                state: State::Live(id),
                heading,
                core: Some(BlockPos::new(0, 0, 0)),
                loose: false,
                bounds: spaces.get(key).map_or(([0; 3], [0; 3]), bounds),
                before: pose,
            },
        );
        Ok((key, moved))
    }
}

/// 空间里有方块的范围。
pub(crate) fn bounds(space: &Space) -> (Cell3, Cell3) {
    let cells = space.cells();
    let first = cells.first().map_or([0; 3], |(p, _)| cell(*p));
    cells.iter().fold((first, first), |(lo, hi), (p, _)| {
        let c = cell(*p);
        (
            std::array::from_fn(|i| lo[i].min(c[i])),
            std::array::from_fn(|i| hi[i].max(c[i])),
        )
    })
}

/// 空间里的方块换成物理格子。
pub(crate) fn grid_of(space: &Space, catalog: &Catalog, heading: Heading) -> Grid {
    let mut grid = Grid::new();
    for (p, block) in space.cells() {
        if let Some(c) = catalog.cell(block) {
            grid.set(heading.turn(cell(p)), c);
        }
    }
    grid
}
