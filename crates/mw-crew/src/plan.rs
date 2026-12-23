use mw_command::Area;
use mw_coord::{coord, Coord};

/// 一次下挖或加高最多多少层。
pub const MAX_LAYERS: i32 = 16;
/// 一次命令最多生成多少个任务。
pub const MAX_TASKS: usize = 65_536;
/// 整平时一列最多向上削、向下补多少格。
const LEVEL_REACH: Coord = 32;

/// 对一块区域下达的工作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// 每一列从地面往下挖这么多层。
    Dig(i32),
    /// 每一列在地面上加高这么多层。
    Fill(i32),
    /// 整平到这个高度：高出的挖掉，低处补到这一层。
    Level(Coord),
}

/// 一格的任务。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task {
    /// 要改的格子。
    pub pos: [Coord; 3],
    /// 真为放方块，假为挖掉。
    pub fill: bool,
}

/// 生成任务。`surface` 给出一列地面方块的高度，没载入或没有地面返回 `None`，该列跳过。
/// `level` 是整平的目标层（地面方块所在高度）。先全部下挖（从高到低），再全部放置（从低到高）。
pub fn plan(
    area: Area,
    job: Job,
    mut surface: impl FnMut(Coord, Coord) -> Option<Coord>,
) -> Vec<Task> {
    let mut digs = Vec::new();
    let mut fills = Vec::new();
    'columns: for (row, z) in (area.min[1]..=area.max[1]).enumerate() {
        for i in 0..area.size()[0] {
            // 来回走蛇形，飞行机不用每行飞回头。
            let x = if row % 2 == 0 {
                area.min[0] + coord(i)
            } else {
                area.max[0] - coord(i)
            };
            let Some(top) = surface(x, z) else { continue };
            let (dig, fill) = match job {
                Job::Dig(n) => ((top - coord(n.clamp(1, MAX_LAYERS)) + 1, top), (1, 0)),
                Job::Fill(n) => ((1, 0), (top + 1, top + coord(n.clamp(1, MAX_LAYERS)))),
                Job::Level(to) => (
                    (to + 1, top.min(to.saturating_add(LEVEL_REACH))),
                    (top.max(to.saturating_sub(LEVEL_REACH)) + 1, to),
                ),
            };
            let cell = |y, fill| Task {
                pos: [x, y, z],
                fill,
            };
            digs.extend((dig.0..=dig.1).map(|y| cell(y, false)));
            fills.extend((fill.0..=fill.1).map(|y| cell(y, true)));
            if digs.len() + fills.len() >= MAX_TASKS {
                break 'columns;
            }
        }
    }
    // 稳定排序保住层内的蛇形顺序。
    digs.sort_by_key(|t| -t.pos[1]);
    fills.sort_by_key(|t| t.pos[1]);
    digs.append(&mut fills);
    digs.truncate(MAX_TASKS);
    digs
}
