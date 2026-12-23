//! 地图的一块区域：固定边长的列表格与它的文件字节。

use crate::column::Column;
use mw_coord::{coord, Coord};

/// 区域边长（方块）。
pub const REGION: i32 = 128;
const CELLS: usize = (REGION * REGION) as usize;
const MAGIC: [u8; 4] = *b"MWR1";
const RECORD: usize = 10;

/// 区域坐标：列坐标按 [`REGION`] 向下取整。
pub type RegionPos = (Coord, Coord);

/// 列 `(x, z)` 所在的区域。
pub fn region_of(x: Coord, z: Coord) -> RegionPos {
    (x.div_euclid(coord(REGION)), z.div_euclid(coord(REGION)))
}

fn index(x: Coord, z: Coord) -> usize {
    (z.rem_euclid(coord(REGION)) * coord(REGION) + x.rem_euclid(coord(REGION))) as usize
}

/// [`REGION`] 见方的一块已探索地表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    cells: Vec<Option<Column>>,
    len: usize,
}

impl Default for Region {
    fn default() -> Self {
        Self {
            cells: vec![None; CELLS],
            len: 0,
        }
    }
}

impl Region {
    /// 已探索的列数。
    pub fn len(&self) -> usize {
        self.len
    }

    /// 是否一列都没有。
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub(crate) fn get(&self, x: Coord, z: Coord) -> Option<Column> {
        self.cells[index(x, z)]
    }

    pub(crate) fn set(&mut self, x: Coord, z: Coord, column: Column) {
        let old = self.cells[index(x, z)].replace(column);
        self.len += usize::from(old.is_none());
    }

    /// 区域文件的字节：4 字节标识，之后每列 10 字节
    /// （格号 2 字节、高度 4 字节，均为小端；颜色 3 字节，水深 1 字节）。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(MAGIC.len() + self.len * RECORD);
        out.extend_from_slice(&MAGIC);
        for (i, c) in self.cells.iter().enumerate() {
            if let Some(c) = c {
                out.extend_from_slice(&(i as u16).to_le_bytes());
                out.extend_from_slice(&c.height.to_le_bytes());
                out.extend_from_slice(&c.color);
                out.push(c.water);
            }
        }
        out
    }

    /// 读回 [`Self::to_bytes`] 的结果。标识不对或格号越界时返回 `None`，末尾残片丢弃。
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut region = Self::default();
        for r in bytes.strip_prefix(&MAGIC)?.chunks_exact(RECORD) {
            let cell = region
                .cells
                .get_mut(u16::from_le_bytes([r[0], r[1]]) as usize)?;
            let column = Column {
                height: i32::from_le_bytes([r[2], r[3], r[4], r[5]]),
                color: [r[6], r[7], r[8]],
                water: r[9],
            };
            region.len += usize::from(cell.replace(column).is_none());
        }
        Some(region)
    }
}
