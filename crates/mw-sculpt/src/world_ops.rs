//! 世界读写抽象、安全边界校验与批量提交逻辑。

use mw_world::{
    delta, BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, Coord, LocalPos, World,
};
use std::collections::{BTreeMap, HashMap};
use std::fmt;

use crate::history::{Change, EditRecord, History};
use crate::region::Region;

/// 单次编辑默认允许的最大格数。
pub const MAX_EDIT_CELLS: usize = 262_144;
/// 允许编辑的最大垂直绝对坐标。
pub const MAX_ABS_Y: i32 = 4096;
/// 允许编辑的最大水平绝对坐标（取自世界层统一水平上限）。
pub const MAX_ABS_XZ: Coord = mw_world::HORIZONTAL_LIMIT as Coord;
/// 几何图形与笔刷允许的最大半径。
pub const MAX_RADIUS: u32 = 64;
/// 柱体等图形允许的最大高度。
pub const MAX_HEIGHT: u32 = 128;
/// 地形平滑允许的最大迭代次数。
pub const MAX_SMOOTH_ITERATIONS: u32 = 32;

/// 体素雕刻操作失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SculptError {
    /// 尚未设置完整选区（需要两个角点）。
    NoSelection,
    /// 剪贴板为空。
    NoClipboard,
    /// 编辑或选区体积超过上限。
    TooLarge {
        /// 请求的格数。
        cells: u64,
        /// 允许的上限。
        max: usize,
    },
    /// 坐标超出世界编辑边界。
    OutOfBounds,
    /// 目标区块尚未加载。
    UnloadedChunk(ChunkPos),
    /// 目标方块带外部状态，不允许通过雕刻放置或覆盖。
    StatefulBlock(BlockPos),
    /// 撤销或重做栈为空。
    EmptyHistory,
    /// 参数非法。
    InvalidParam(String),
}

impl fmt::Display for SculptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSelection => write!(f, "no selection set"),
            Self::NoClipboard => write!(f, "clipboard is empty"),
            Self::TooLarge { cells, max } => {
                write!(f, "operation touches {cells} cells, exceeding max {max}")
            }
            Self::OutOfBounds => write!(f, "position is out of world edit bounds"),
            Self::UnloadedChunk(c) => write!(f, "chunk ({}, {}, {}) is not loaded", c.x, c.y, c.z),
            Self::StatefulBlock(p) => {
                write!(f, "stateful block refused at ({}, {}, {})", p.x, p.y, p.z)
            }
            Self::EmptyHistory => write!(f, "history stack is empty"),
            Self::InvalidParam(msg) => write!(f, "invalid parameter: {msg}"),
        }
    }
}

impl std::error::Error for SculptError {}

/// 一次提交的统计结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EditSummary {
    /// 实际改变的格数。
    pub changed: usize,
    /// 因原有方块带外部状态或被宿主拒写而跳过的格数。
    pub skipped_stateful: usize,
    /// 去重后的候选格数。
    pub total: usize,
}

/// 雕刻规则依赖的最小世界接口。
pub trait SculptWorld {
    /// 读取指定坐标方块；区块未加载时返回 `None`。
    fn block(&self, pos: BlockPos) -> Option<BlockId>;
    /// 判断方块编号是否带外部状态（如容器、交互设备、多格整机）。
    fn is_stateful(&self, id: BlockId) -> bool;
    /// 判断方块是否为实心方块。
    fn is_solid(&self, id: BlockId) -> bool;
    /// 判断方块是否为液体方块。
    fn is_liquid(&self, id: BlockId) -> bool;
    /// 判断宿主是否允许改写该坐标（默认允许）。
    fn may_edit(&self, _pos: BlockPos) -> bool {
        true
    }
    /// 批量写入改动，返回实际改变的格数。
    fn apply_batch(&mut self, edits: &[(BlockPos, BlockId)]) -> usize;
}

/// 将 `mw_world::World` 与 `BlockRegistry` 适配为 [`SculptWorld`]。
pub struct WorldAdapter<'a> {
    world: &'a mut World,
    registry: &'a dyn BlockRegistry,
}

impl<'a> WorldAdapter<'a> {
    /// 创建适配器。
    pub fn new(world: &'a mut World, registry: &'a dyn BlockRegistry) -> Self {
        Self { world, registry }
    }
}

impl SculptWorld for WorldAdapter<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.world.block(pos)
    }

    fn is_stateful(&self, id: BlockId) -> bool {
        self.registry.is_usable(id) || self.registry.body(id).is_some()
    }

    fn is_solid(&self, id: BlockId) -> bool {
        self.registry.is_solid(id)
    }

    fn is_liquid(&self, id: BlockId) -> bool {
        self.registry.is_liquid(id)
    }

    fn may_edit(&self, pos: BlockPos) -> bool {
        self.world.may_edit(pos)
    }

    fn apply_batch(&mut self, edits: &[(BlockPos, BlockId)]) -> usize {
        let mut by_chunk: BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>> = BTreeMap::new();
        for &(pos, id) in edits {
            by_chunk
                .entry(pos.chunk())
                .or_default()
                .push((pos.local(), id));
        }
        let mut changed = 0;
        for (chunk, list) in by_chunk {
            changed += self.world.edit_chunk(chunk, &list, self.registry);
        }
        changed
    }
}

/// 校验单格坐标是否位于允许编辑范围内。
pub fn check_bounds(pos: BlockPos) -> Result<(), SculptError> {
    if !mw_world::in_horizontal_bounds(i64::from(pos.x), i64::from(pos.z))
        || delta(pos.y, 0).unsigned_abs() > MAX_ABS_Y as u32
    {
        return Err(SculptError::OutOfBounds);
    }
    Ok(())
}

/// 校验选区所有角点是否位于允许编辑范围内。
pub fn check_region_bounds(region: Region) -> Result<(), SculptError> {
    check_bounds(region.min)?;
    check_bounds(region.max)
}

/// 校验选区边界与格数上限。
pub fn check_region_size(region: Region, max_cells: usize) -> Result<(), SculptError> {
    check_region_bounds(region)?;
    let cells = region.volume();
    if cells > max_cells as u64 {
        return Err(SculptError::TooLarge {
            cells,
            max: max_cells,
        });
    }
    Ok(())
}

/// 校验、去重并提交一批方块编辑，同时将实际改动记录到历史栈。
///
/// 规则：
/// - 全部校验（格数上限、世界边界、区块已加载、目标方块非有状态）在写入前完成，失败时不修改世界。
/// - 重复坐标按后写覆盖先写去重。
/// - 原有方块为有状态方块或被宿主拒写且与目标不同时，跳过该格并计入 `skipped_stateful`。
pub fn commit_edits<W: SculptWorld + ?Sized>(
    world: &mut W,
    edits: &[(BlockPos, BlockId)],
    label: &str,
    history: &mut History,
    max_cells: usize,
) -> Result<EditSummary, SculptError> {
    if edits.len() > max_cells {
        return Err(SculptError::TooLarge {
            cells: edits.len() as u64,
            max: max_cells,
        });
    }
    let mut index_by_pos: HashMap<BlockPos, usize> = HashMap::with_capacity(edits.len());
    let mut deduped: Vec<(BlockPos, BlockId)> = Vec::with_capacity(edits.len());
    for &(pos, new) in edits {
        if let Some(&idx) = index_by_pos.get(&pos) {
            deduped[idx].1 = new;
        } else {
            index_by_pos.insert(pos, deduped.len());
            deduped.push((pos, new));
        }
    }
    let mut changes = Vec::new();
    let mut batch = Vec::new();
    let mut skipped_stateful = 0;
    for &(pos, new) in &deduped {
        check_bounds(pos)?;
        let Some(old) = world.block(pos) else {
            return Err(SculptError::UnloadedChunk(pos.chunk()));
        };
        if world.is_stateful(new) {
            return Err(SculptError::StatefulBlock(pos));
        }
        if old == new {
            continue;
        }
        if world.is_stateful(old) || !world.may_edit(pos) {
            skipped_stateful += 1;
            continue;
        }
        changes.push(Change { pos, old, new });
        batch.push((pos, new));
    }
    let changed = if batch.is_empty() {
        0
    } else {
        let applied = world.apply_batch(&batch);
        history.push(EditRecord {
            label: label.into(),
            changes,
        });
        applied
    };
    Ok(EditSummary {
        changed,
        skipped_stateful,
        total: deduped.len(),
    })
}
