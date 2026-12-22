//! 跟踪多间空间：只在相关改动后重检，按格数预算推进。

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos};

use crate::gaps::{near, touches, MAX_GAPS};
use crate::recall::{decode, Last, Recalled};
use crate::scan::{Formed, Scan, Verdict};
use crate::shell::{holes, Limits, Shell};

/// 空间编号，决定重检顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RoomId(pub u32);

/// 一间空间的跟踪状态。
#[derive(Clone, Debug)]
pub struct Room {
    seed: BlockPos,
    verdict: Option<Verdict>,
    scan: Option<Scan>,
    /// 上次成形的结果；结论还是成形时就在 `verdict` 里，不存第二份。
    last: Option<Formed>,
    /// 上次成形之后，碰到它的格改成了什么。
    edits: BTreeMap<BlockPos, Shell>,
    /// 检测时问到却不在场的区块，任何一个回来都要重检。
    absent: BTreeSet<ChunkPos>,
}

fn last<'a>(verdict: &'a Option<Verdict>, kept: &'a Option<Formed>) -> Option<&'a Formed> {
    match verdict {
        Some(Verdict::Formed(f)) => Some(f),
        _ => kept.as_ref(),
    }
}

impl Room {
    /// 检测起点。
    pub fn seed(&self) -> BlockPos {
        self.seed
    }

    /// 最近一次完成的结论；检查中时保留上一次的结果。
    pub fn verdict(&self) -> Option<&Verdict> {
        self.verdict.as_ref()
    }

    /// 是否还有未完成的检测。此时上层应保留在制批次、不开新批。
    pub fn checking(&self) -> bool {
        self.scan.is_some()
    }

    /// `pos` 是否在上次成形时的内部或边界上；现在漏着也照上次成形算。
    pub fn holds(&self, pos: BlockPos) -> bool {
        last(&self.verdict, &self.last).is_some_and(|f| touches(&f.interior, pos))
    }

    fn restart(&mut self, limits: Limits) {
        self.scan = Some(Scan::new(self.seed, limits));
        self.absent.clear();
    }

    /// 推进一次检测。没载入的格按上次成形时的样子算；没成形过就照旧等它载入。
    fn step<W, F>(&mut self, world: &W, classify: F, budget: u64) -> (u64, bool)
    where
        W: BlockAccess + ?Sized,
        F: Fn(BlockId) -> Shell,
    {
        let Some(scan) = self.scan.as_mut() else {
            return (0, false);
        };
        let formed = last(&self.verdict, &self.last);
        let seen = Recalled {
            world,
            classify,
            last: formed.map(|formed| Last {
                formed,
                edits: &self.edits,
            }),
            absent: RefCell::new(&mut self.absent),
        };
        let (spent, verdict) = scan.step(&seen, decode, budget);
        let Some(mut verdict) = verdict else {
            return (spent, false);
        };
        // 上次的内部和边界都答得出，走到答不出的格说明边界破了，不必等外面的区块。
        if let (Verdict::Unloaded(_), Some(formed)) = (&verdict, formed) {
            // 上次成形之后的改动都记着，不必为找洞再扫一遍；存档与世界不符时才扫。
            let opened = |(&p, &s): (&BlockPos, &Shell)| {
                (s == Shell::Open && !formed.interior.contains(p)).then_some(p)
            };
            let mut gaps: Vec<_> = self.edits.iter().filter_map(opened).collect();
            gaps.truncate(MAX_GAPS);
            if gaps.is_empty() {
                gaps = holes(&seen, &formed.interior, decode);
            }
            if !gaps.is_empty() {
                verdict = Verdict::Leaking(gaps);
            }
        }
        if matches!(verdict, Verdict::Formed(_)) {
            self.last = None;
            self.edits.clear();
        }
        if let Some(Verdict::Formed(f)) = self.verdict.replace(verdict) {
            if !matches!(self.verdict, Some(Verdict::Formed(_))) {
                self.last = Some(f);
            }
        }
        self.scan = None;
        (spent, true)
    }

    fn affected(&self, pos: BlockPos) -> bool {
        if pos == self.seed || self.scan.as_ref().is_some_and(|s| s.touches(pos)) {
            return true;
        }
        match &self.verdict {
            Some(Verdict::Formed(f)) => touches(&f.interior, pos),
            // 不补洞、改从里面隔开也能封住；外面有区块没载入时，搭在洞外的墙也算。
            Some(Verdict::Leaking(gaps)) => {
                near(gaps, pos) || self.holds(pos) || !self.absent.is_empty()
            }
            // 超限、未加载或起点无效时没有完整内部，任何外壳改动都值得重试。
            Some(_) => true,
            None => false,
        }
    }
}

/// 全部被跟踪的空间。
#[derive(Clone, Debug)]
pub struct Rooms {
    limits: Limits,
    rooms: BTreeMap<RoomId, Room>,
    next: u32,
}

impl Rooms {
    /// 用给定上限建立空表。
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            rooms: BTreeMap::new(),
            next: 0,
        }
    }

    /// 登记一个检测起点，下一次 [`Rooms::step`] 开始检测。
    pub fn add(&mut self, seed: BlockPos) -> RoomId {
        let id = RoomId(self.next);
        self.next += 1;
        let scan = Some(Scan::new(seed, self.limits));
        let room = Room {
            seed,
            verdict: None,
            scan,
            last: None,
            edits: BTreeMap::new(),
            absent: BTreeSet::new(),
        };
        self.rooms.insert(id, room);
        id
    }

    /// 登记一间存档里成形、但现在没法整间核对的空间：没载入的部分按 `formed` 算，马上开始检测。
    pub fn recall(&mut self, seed: BlockPos, formed: Formed) -> RoomId {
        let id = self.add(seed);
        if let Some(room) = self.rooms.get_mut(&id) {
            room.last = Some(formed);
        }
        id
    }

    /// 用读档时核对过摘要的结果登记一间空间，不重新洪泛。
    pub fn restore(&mut self, seed: BlockPos, formed: Formed) -> RoomId {
        let id = self.add(seed);
        if let Some(room) = self.rooms.get_mut(&id) {
            room.verdict = Some(Verdict::Formed(formed));
            room.scan = None;
        }
        id
    }

    /// 取消跟踪。
    pub fn remove(&mut self, id: RoomId) -> bool {
        self.rooms.remove(&id).is_some()
    }

    /// 读取一间空间。
    pub fn get(&self, id: RoomId) -> Option<&Room> {
        self.rooms.get(&id)
    }

    /// 强制重检，例如相关区块刚加载。
    pub fn mark(&mut self, id: RoomId) {
        let limits = self.limits;
        if let Some(room) = self.rooms.get_mut(&id) {
            room.restart(limits);
        }
    }

    /// 上次检测时不在场的区块有回来的，就重检那一间。每刻调用，不依赖区块事件是否齐全。
    pub fn revisit<W: BlockAccess + ?Sized>(&mut self, world: &W) {
        let limits = self.limits;
        for room in self.rooms.values_mut() {
            if room
                .absent
                .iter()
                .any(|c| world.block(c.origin()).is_some())
            {
                room.restart(limits);
            }
        }
    }

    /// 方块改动。分类不变（如设备增减、门开关）不触发重检。
    pub fn block_changed<F>(&mut self, pos: BlockPos, old: BlockId, new: BlockId, classify: F)
    where
        F: Fn(BlockId) -> Shell,
    {
        let shell = classify(new);
        if classify(old) == shell {
            return;
        }
        let limits = self.limits;
        for room in self.rooms.values_mut() {
            if room.holds(pos) {
                room.edits.insert(pos, shell);
            }
            if room.affected(pos) {
                room.restart(limits);
            }
        }
    }

    /// 按编号顺序推进未完成的检测，总共查看约 `budget` 格；返回本次出结论的空间。
    pub fn step<W, F>(&mut self, world: &W, classify: F, budget: u64) -> Vec<RoomId>
    where
        W: BlockAccess + ?Sized,
        F: Fn(BlockId) -> Shell,
    {
        let mut left = budget;
        let mut done = Vec::new();
        for (&id, room) in &mut self.rooms {
            if left == 0 {
                break;
            }
            let (spent, finished) = room.step(world, &classify, left);
            left = left.saturating_sub(spent);
            if finished {
                done.push(id);
            }
        }
        done
    }
}
