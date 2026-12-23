//! 剪贴板：区域复制、绕 Y 轴旋转、镜像翻转与粘贴规划。

use crate::region::{Direction, Region};
use crate::world_ops::{check_region_size, SculptError, SculptWorld};
use mw_world::{coord, delta, BlockId, BlockPos};

/// 保存相对锚点偏移的体素三维快照。
///
/// 布局按 `y -> z -> x` 线性存放，与 `mw_world::LocalPos` 一致；
/// `offset` 恒等于复制时 `region.min - anchor`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clipboard {
    /// 尺寸 `[sx, sy, sz]`。
    pub size: [u32; 3],
    /// 最小角相对粘贴锚点的偏移 `[ox, oy, oz]`。
    pub offset: [i32; 3],
    /// 方块数据，长度为 `sx * sy * sz`。
    pub cells: Vec<BlockId>,
}

impl Clipboard {
    /// 从世界读取 `region` 并以 `anchor` 为参考点存入剪贴板。
    pub fn copy<W: SculptWorld + ?Sized>(
        world: &W,
        region: Region,
        anchor: BlockPos,
        max_cells: usize,
    ) -> Result<Self, SculptError> {
        check_region_size(region, max_cells)?;
        let size = region.size();
        let offset = [
            delta(region.min.x, anchor.x),
            delta(region.min.y, anchor.y),
            delta(region.min.z, anchor.z),
        ];
        let mut cells = Vec::with_capacity(region.volume() as usize);
        for pos in region.iter_cells() {
            let Some(id) = world.block(pos) else {
                return Err(SculptError::UnloadedChunk(pos.chunk()));
            };
            cells.push(id);
        }
        Ok(Self {
            size,
            offset,
            cells,
        })
    }

    /// 绕 Y 轴顺时针（从 `+Y` 俯视）旋转 `quarters * 90°`，同步更新 `size`、`offset` 与 `cells`。
    ///
    /// 坐标约定：北 `-Z` -> 东 `+X` -> 南 `+Z` -> 西 `-X`，即 `(dx, dz) -> (-dz, dx)`。
    pub fn rotate_y(&mut self, quarters: u8) {
        let steps = quarters % 4;
        for _ in 0..steps {
            self.rotate_y_90_cw();
        }
    }

    fn rotate_y_90_cw(&mut self) {
        let [sx, sy, sz] = self.size;
        let [ox, oy, oz] = self.offset;
        let new_size = [sz, sy, sx];
        let new_offset = [-(oz + (sz as i32 - 1)), oy, ox];
        let mut next = vec![BlockId(0); self.cells.len()];
        for y in 0..sy {
            for z in 0..sz {
                for x in 0..sx {
                    let src = cell_index(self.size, x, y, z);
                    let nx = sz - 1 - z;
                    let nz = x;
                    let dst = cell_index(new_size, nx, y, nz);
                    next[dst] = self.cells[src];
                }
            }
        }
        self.size = new_size;
        self.offset = new_offset;
        self.cells = next;
    }

    /// 沿给定方向所在轴镜像翻转，同步更新 `offset` 与 `cells`。
    pub fn flip(&mut self, dir: Direction) {
        let [sx, sy, sz] = self.size;
        let [ox, oy, oz] = self.offset;
        let mut next = vec![BlockId(0); self.cells.len()];
        match dir {
            Direction::East | Direction::West => {
                self.offset[0] = -(ox + (sx as i32 - 1));
                for y in 0..sy {
                    for z in 0..sz {
                        for x in 0..sx {
                            let src = cell_index(self.size, x, y, z);
                            let dst = cell_index(self.size, sx - 1 - x, y, z);
                            next[dst] = self.cells[src];
                        }
                    }
                }
            }
            Direction::Up | Direction::Down => {
                self.offset[1] = -(oy + (sy as i32 - 1));
                for y in 0..sy {
                    for z in 0..sz {
                        for x in 0..sx {
                            let src = cell_index(self.size, x, y, z);
                            let dst = cell_index(self.size, x, sy - 1 - y, z);
                            next[dst] = self.cells[src];
                        }
                    }
                }
            }
            Direction::North | Direction::South => {
                self.offset[2] = -(oz + (sz as i32 - 1));
                for y in 0..sy {
                    for z in 0..sz {
                        for x in 0..sx {
                            let src = cell_index(self.size, x, y, z);
                            let dst = cell_index(self.size, x, y, sz - 1 - z);
                            next[dst] = self.cells[src];
                        }
                    }
                }
            }
        }
        self.cells = next;
    }

    /// 生成将剪贴板粘贴至 `anchor` 所需的编辑列表。
    pub fn plan_paste(&self, anchor: BlockPos, ignore_air: bool) -> Vec<(BlockPos, BlockId)> {
        let [sx, sy, sz] = self.size;
        let base = BlockPos::new(
            anchor.x.saturating_add(coord(self.offset[0])),
            anchor.y.saturating_add(coord(self.offset[1])),
            anchor.z.saturating_add(coord(self.offset[2])),
        );
        let mut edits = Vec::with_capacity(self.cells.len());
        for y in 0..sy {
            for z in 0..sz {
                for x in 0..sx {
                    let id = self.cells[cell_index(self.size, x, y, z)];
                    if ignore_air && id == BlockId(0) {
                        continue;
                    }
                    edits.push((base.offset([x as i32, y as i32, z as i32]), id));
                }
            }
        }
        edits
    }
}

fn cell_index(size: [u32; 3], x: u32, y: u32, z: u32) -> usize {
    let [sx, _, sz] = size;
    ((y as usize) * (sz as usize) + (z as usize)) * (sx as usize) + (x as usize)
}
