//! 跟踪多间空间：只在相关改动后重检，按格数预算推进。

use std::collections::BTreeMap;

use mw_world::{BlockAccess, BlockId, BlockPos};

use crate::gaps::{near, touches};
use crate::scan::{Formed, Scan, Verdict};
use crate::shell::{Limits, Shell};

/// 空间编号，决定重检顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RoomId(pub u32);

/// 一间空间的跟踪状态。
#[derive(Clone, Debug)]
pub struct Room {
    seed: BlockPos,
    verdict: Option<Verdict>,
    scan: Option<Scan>,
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

    fn affected(&self, pos: BlockPos) -> bool {
        if pos == self.seed || self.scan.as_ref().is_some_and(|s| s.touches(pos)) {
            return true;
        }
        match &self.verdict {
            Some(Verdict::Formed(f)) => touches(&f.interior, pos),
            Some(Verdict::Leaking(gaps)) => near(gaps, pos),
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
        };
        self.rooms.insert(id, room);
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
            room.scan = Some(Scan::new(room.seed, limits));
        }
    }

    /// 方块改动。分类不变（如设备增减、门开关）不触发重检。
    pub fn block_changed<F>(&mut self, pos: BlockPos, old: BlockId, new: BlockId, classify: F)
    where
        F: Fn(BlockId) -> Shell,
    {
        if classify(old) == classify(new) {
            return;
        }
        let limits = self.limits;
        for room in self.rooms.values_mut() {
            if room.affected(pos) {
                room.scan = Some(Scan::new(room.seed, limits));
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
            let Some(scan) = room.scan.as_mut() else {
                continue;
            };
            let (spent, verdict) = scan.step(world, &classify, left);
            left = left.saturating_sub(spent);
            if let Some(verdict) = verdict {
                room.verdict = Some(verdict);
                room.scan = None;
                done.push(id);
            }
        }
        done
    }
}
