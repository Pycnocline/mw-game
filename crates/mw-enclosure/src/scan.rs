//! 按竖直游程推进的洪泛检测。

use mw_world::{coord, BlockAccess, BlockId, BlockPos, Coord};
use std::collections::{BTreeSet, VecDeque};

use crate::gaps::{self, near, touches};
use crate::interior::{Interior, Run};
use crate::shell::{face, Limits, Shell, NEAR};

/// 成形结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formed {
    /// 内部游程。
    pub interior: Interior,
    /// 边界上的门，按坐标排序。
    pub doors: Vec<BlockPos>,
    /// 边界摘要，载入时用 [`crate::digest`] 核对。
    pub digest: u64,
}

/// 超限时建议放隔断的位置：垂直于某水平轴的一个平面。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partition {
    /// `true` 表示平面垂直于 x 轴，否则垂直于 z 轴。
    pub along_x: bool,
    /// 平面所在坐标。
    pub at: Coord,
}

/// 检测结论。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 围合完整。
    Formed(Formed),
    /// 有缺口；坐标按顺序排列，最多 [`MAX_GAPS`] 个。
    Leaking(Vec<BlockPos>),
    /// 内部超过上限。
    TooLarge(Partition),
    /// 碰到未加载的格，加载后重检。
    Unloaded(BlockPos),
    /// 起点本身就是外壳。
    BadSeed,
}

/// 一次可分步推进的检测。世界在途中发生相关改动时应丢弃并重建。
#[derive(Clone, Debug)]
pub struct Scan {
    seed: BlockPos,
    limits: Limits,
    started: bool,
    interior: Interior,
    queue: VecDeque<Run>,
    doors: BTreeSet<BlockPos>,
    gaps: BTreeSet<BlockPos>,
    digest: u64,
}

enum Column {
    Closed(Run),
    /// 敞开列，附带已走到的上端。
    Open(Coord),
}

struct Ctx<'a, W: ?Sized, F> {
    world: &'a W,
    classify: F,
    spent: u64,
}

impl<W: BlockAccess + ?Sized, F: Fn(BlockId) -> Shell> Ctx<'_, W, F> {
    fn shell(&mut self, pos: BlockPos) -> Result<Shell, BlockPos> {
        self.spent += 1;
        self.world.block(pos).map(&self.classify).ok_or(pos)
    }

    /// 从一个开放格向上下延伸；超过高度上限仍未碰到外壳视为敞开。
    fn column(&mut self, from: BlockPos, height: u32) -> Result<Column, BlockPos> {
        let max = i64::from(height);
        let (mut lo, mut hi) = (from.y, from.y);
        while i64::from(hi) - i64::from(lo) < max
            && self.shell(BlockPos::new(from.x, hi + 1, from.z))? == Shell::Open
        {
            hi += 1;
        }
        while i64::from(hi) - i64::from(lo) < max
            && self.shell(BlockPos::new(from.x, lo - 1, from.z))? == Shell::Open
        {
            lo -= 1;
        }
        if i64::from(hi) - i64::from(lo) >= max {
            return Ok(Column::Open(hi));
        }
        let (x, z) = (from.x, from.z);
        Ok(Column::Closed(Run { x, z, lo, hi }))
    }
}

impl Scan {
    /// 从 `seed`（内部任意一格，例如控制器前方）开始。
    pub fn new(seed: BlockPos, limits: Limits) -> Self {
        Self {
            seed,
            limits,
            started: false,
            interior: Interior::default(),
            queue: VecDeque::new(),
            doors: BTreeSet::new(),
            gaps: BTreeSet::new(),
            digest: 0,
        }
    }

    /// 改动 `pos` 是否可能影响本次检测。
    pub fn touches(&self, pos: BlockPos) -> bool {
        touches(&self.interior, pos) || pos == self.seed || near(&self.gaps, pos)
    }

    /// 推进检测，查看约 `budget` 格后返回；一段游程不拆分。未完成返回 `None`。
    pub fn step<W, F>(&mut self, world: &W, classify: F, budget: u64) -> (u64, Option<Verdict>)
    where
        W: BlockAccess + ?Sized,
        F: Fn(BlockId) -> Shell,
    {
        let mut ctx = Ctx {
            world,
            classify,
            spent: 0,
        };
        let verdict = match self.advance(&mut ctx, budget) {
            Ok(v) => v,
            Err(unloaded) => Some(Verdict::Unloaded(unloaded)),
        };
        (ctx.spent, verdict)
    }

    fn advance<W, F>(
        &mut self,
        ctx: &mut Ctx<'_, W, F>,
        budget: u64,
    ) -> Result<Option<Verdict>, BlockPos>
    where
        W: BlockAccess + ?Sized,
        F: Fn(BlockId) -> Shell,
    {
        if !self.started {
            if budget == 0 {
                return Ok(None);
            }
            self.started = true;
            if ctx.shell(self.seed)? != Shell::Open {
                return Ok(Some(Verdict::BadSeed));
            }
            match ctx.column(self.seed, self.limits.max_height)? {
                Column::Closed(run) => self.admit(run),
                Column::Open(_) => return Ok(Some(Verdict::Leaking(vec![self.seed]))),
            }
        }
        while self.interior.cells() <= self.limits.max_cells {
            if ctx.spent >= budget && !self.queue.is_empty() {
                return Ok(None);
            }
            let Some(run) = self.queue.pop_front() else {
                return Ok(Some(self.finish()));
            };
            self.expand(ctx, run)?;
        }
        Ok(Some(Verdict::TooLarge(self.partition())))
    }

    fn admit(&mut self, run: Run) {
        self.interior.insert(run);
        self.queue.push_back(run);
    }

    fn boundary(&mut self, pos: BlockPos, dir: usize, shell: Shell) {
        if shell == Shell::Door {
            self.doors.insert(pos);
        }
        self.digest = self.digest.wrapping_add(face(pos, dir, shell));
    }

    fn expand<W, F>(&mut self, ctx: &mut Ctx<'_, W, F>, run: Run) -> Result<(), BlockPos>
    where
        W: BlockAccess + ?Sized,
        F: Fn(BlockId) -> Shell,
    {
        for (dir, y) in [(4, run.hi + 1), (5, run.lo - 1)] {
            let end = BlockPos::new(run.x, y, run.z);
            let shell = ctx.shell(end)?;
            self.boundary(end, dir, shell);
        }
        for (dir, step) in NEAR.iter().enumerate().take(4) {
            let (x, z) = (run.x + coord(step[0]), run.z + coord(step[2]));
            let mut y = run.lo;
            while y <= run.hi {
                if let Some(top) = self.interior.top_at(x, y, z) {
                    y = top + 1;
                    continue;
                }
                let pos = BlockPos::new(x, y, z);
                let shell = ctx.shell(pos)?;
                if shell != Shell::Open {
                    self.boundary(pos, dir, shell);
                    y += 1;
                    continue;
                }
                match ctx.column(pos, self.limits.max_height)? {
                    Column::Closed(next) => {
                        self.admit(next);
                        y = next.hi + 1;
                    }
                    Column::Open(hi) => {
                        let at = gaps::locate(ctx.world, &ctx.classify, &mut ctx.spent, run, *step);
                        gaps::record(&mut self.gaps, at);
                        y = hi + 1;
                    }
                }
            }
        }
        Ok(())
    }

    fn finish(&mut self) -> Verdict {
        if !self.gaps.is_empty() {
            return Verdict::Leaking(self.gaps.iter().copied().collect());
        }
        Verdict::Formed(Formed {
            interior: self.interior.clone(),
            doors: self.doors.iter().copied().collect(),
            digest: self.digest,
        })
    }

    fn partition(&self) -> Partition {
        let (min, max) = self.interior.bounds().unwrap_or((self.seed, self.seed));
        let along_x = max.x - min.x >= max.z - min.z;
        let (lo, hi) = if along_x {
            (min.x, max.x)
        } else {
            (min.z, max.z)
        };
        Partition {
            along_x,
            at: lo + (hi - lo) / 2,
        }
    }
}

/// 一次做完整个检测。
pub fn check<W, F>(world: &W, classify: F, seed: BlockPos, limits: Limits) -> Verdict
where
    W: BlockAccess + ?Sized,
    F: Fn(BlockId) -> Shell,
{
    let mut scan = Scan::new(seed, limits);
    loop {
        if let (_, Some(verdict)) = scan.step(world, &classify, u64::MAX) {
            return verdict;
        }
    }
}
