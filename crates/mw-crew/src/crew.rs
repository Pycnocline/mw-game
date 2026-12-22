use crate::plan::Task;
use glam::Vec3;
use std::collections::VecDeque;

/// 一个工程仓配的飞行机数。
pub const DRONES: usize = 4;
const STEP_MS: u32 = 50;
/// 一次最多补算的时长。
const MAX_CATCH_UP_MS: u32 = 500;
/// 飞行速度，格每秒。
const SPEED: f32 = 16.;
/// 到场后施工一格的时间。
const WORK_MS: u32 = 200;
/// 缺料或仓满后歇多久再试。
const RETRY_MS: u32 = 2000;
/// 装一批货、卸一批货各要的时间。
const HAUL_MS: u32 = 500;
/// 没有货可运时隔多久再问。
const HAUL_IDLE_MS: u32 = 1000;

/// 停工原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 工程仓里没有要填的材料。
    NoMaterial,
    /// 工程仓放不下挖出的东西。
    DepotFull,
}

/// 宿主做完一格的回答。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// 做完了。
    Done,
    /// 这一格不该动（已经是目标状态、受保护等）。
    Skip,
    /// 区块没载入，排到队尾。
    Unloaded,
    /// 停工，任务留在队首。
    Stall(Stall),
}

/// 一趟成批运料：先回工程仓装货，再飞到 `at` 卸下。货物本身由宿主记账。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Haul {
    /// 宿主给这批货的编号。
    pub id: u64,
    /// 卸货地点。
    pub at: [i32; 3],
}

/// 宿主的施工接口。
pub trait Site {
    /// 现在就改这一格。
    fn work(&mut self, task: Task) -> Outcome;

    /// 待命中的空闲飞行机来领货。`carried` 是已经在运的编号。
    fn haul(&mut self, _carried: &[u64]) -> Result<Option<Haul>, Stall> {
        Ok(None)
    }

    /// 货运到了。
    fn deliver(&mut self, _id: u64) {}
}

#[derive(Clone, Copy, Debug, Default)]
struct Drone {
    pos: Vec3,
    task: Option<Task>,
    haul: Option<Haul>,
    loaded: bool,
    worked_ms: u32,
}

/// 一组飞行机和它们的任务队列。
#[derive(Debug, Default)]
pub struct Crew {
    home: [i32; 3],
    drones: Vec<Drone>,
    queue: VecDeque<Task>,
    carry_ms: u32,
    rest_ms: u32,
    stall: Option<Stall>,
    reported: Option<Stall>,
    standby: bool,
    haul_wait_ms: u32,
}

impl Crew {
    /// 从 `home` 处的工程仓接一批任务，排在已有任务后面。换了工程仓时旧任务作废。
    pub fn order(&mut self, home: [i32; 3], tasks: Vec<Task>) {
        if self.drones.is_empty() || self.home != home {
            self.cancel();
            self.home = home;
            let at = perch(home);
            self.drones = (0..DRONES)
                .map(|_| Drone {
                    pos: at,
                    ..Drone::default()
                })
                .collect();
        }
        self.queue.extend(tasks);
        self.rest_ms = 0;
    }

    /// 待命：空闲的飞行机向宿主领货，做完任务也不收起。
    pub fn set_standby(&mut self, standby: bool) {
        self.standby = standby;
    }

    /// 撤销全部任务，飞行机收回。
    pub fn cancel(&mut self) {
        self.drones.clear();
        self.queue.clear();
        self.stall = None;
        self.reported = None;
        self.rest_ms = 0;
        self.standby = false;
        self.haul_wait_ms = 0;
    }

    /// 当前工程仓位置；没有飞行机在外时返回 `None`。
    pub fn home(&self) -> Option<[i32; 3]> {
        (!self.drones.is_empty()).then_some(self.home)
    }

    /// 还没做完的格数。
    pub fn remaining(&self) -> usize {
        self.queue.len() + self.drones.iter().filter(|d| d.task.is_some()).count()
    }

    /// 还没做完的任务，正在施工的排在前面；存档用，读回后交给 [`Crew::order`]。
    pub fn pending(&self) -> Vec<Task> {
        let held = self.drones.iter().filter_map(|d| d.task);
        held.chain(self.queue.iter().copied()).collect()
    }

    /// 当前停工原因。
    pub fn stall(&self) -> Option<Stall> {
        self.stall
    }

    /// 新出现的停工原因，每种连续停工只报一次。
    pub fn take_new_stall(&mut self) -> Option<Stall> {
        let new = self.stall.filter(|_| self.stall != self.reported);
        if new.is_some() {
            self.reported = self.stall;
        }
        new
    }

    /// 每架飞行机的位置与是否正在施工。
    pub fn drones(&self) -> impl Iterator<Item = (Vec3, bool)> + '_ {
        self.drones.iter().map(|d| (d.pos, d.worked_ms > 0))
    }

    /// 按固定步长推进 `ms` 毫秒。返回这次是否刚好把全部任务做完。
    pub fn advance(&mut self, ms: u32, site: &mut dyn Site) -> bool {
        if self.drones.is_empty() {
            return false;
        }
        let before = self.remaining();
        self.carry_ms += ms.min(MAX_CATCH_UP_MS);
        while self.carry_ms >= STEP_MS {
            self.carry_ms -= STEP_MS;
            self.step(site);
        }
        let done = before > 0 && self.remaining() == 0;
        // 收工后飞回工程仓，到齐就收起来。
        let at = perch(self.home);
        let home = |d: &Drone| d.haul.is_none() && d.pos.distance(at) < 0.5;
        if !self.standby && self.remaining() == 0 && self.drones.iter().all(home) {
            self.cancel();
        }
        done
    }

    fn step(&mut self, site: &mut dyn Site) {
        self.rest_ms = self.rest_ms.saturating_sub(STEP_MS);
        self.haul_wait_ms = self.haul_wait_ms.saturating_sub(STEP_MS);
        let fly = SPEED * STEP_MS as f32 / 1000.;
        for i in 0..self.drones.len() {
            let mut d = self.drones[i];
            if d.task.is_none() && d.haul.is_none() && self.rest_ms == 0 {
                d.task = self.queue.pop_front();
                if d.task.is_none() {
                    d.haul = self.next_haul(site);
                    d.loaded = false;
                }
            }
            let goal = match (d.task, d.haul) {
                (Some(t), _) => perch(t.pos),
                (None, Some(h)) if d.loaded => perch(h.at),
                _ => perch(self.home),
            };
            let gap = goal - d.pos;
            if gap.length() > fly {
                d.pos += gap.normalize() * fly;
                d.worked_ms = 0;
            } else {
                d.pos = goal;
                if d.task.is_some() || d.haul.is_some() {
                    d.worked_ms += STEP_MS;
                }
                if let Some(task) = d.task.filter(|_| d.worked_ms >= WORK_MS) {
                    d.worked_ms = 0;
                    d.task = None;
                    self.finish(task, site.work(task));
                } else if let Some(haul) = d.haul.filter(|_| d.worked_ms >= HAUL_MS) {
                    d.worked_ms = 0;
                    if d.loaded {
                        d.haul = None;
                        site.deliver(haul.id);
                    }
                    d.loaded = !d.loaded;
                }
            }
            self.drones[i] = d;
        }
    }

    fn next_haul(&mut self, site: &mut dyn Site) -> Option<Haul> {
        if !self.standby || self.haul_wait_ms > 0 {
            return None;
        }
        let carried: Vec<u64> = self
            .drones
            .iter()
            .filter_map(|d| d.haul)
            .map(|h| h.id)
            .collect();
        match site.haul(&carried) {
            Ok(Some(haul)) => {
                self.stall = None;
                self.reported = None;
                Some(haul)
            }
            Ok(None) => {
                self.haul_wait_ms = HAUL_IDLE_MS;
                None
            }
            Err(why) => {
                self.stall = Some(why);
                self.haul_wait_ms = RETRY_MS;
                None
            }
        }
    }

    fn finish(&mut self, task: Task, outcome: Outcome) {
        match outcome {
            Outcome::Done | Outcome::Skip => {
                self.stall = None;
                self.reported = None;
            }
            Outcome::Unloaded => self.queue.push_back(task),
            Outcome::Stall(why) => {
                self.queue.push_front(task);
                self.stall = Some(why);
                self.rest_ms = RETRY_MS;
            }
        }
    }
}

/// 在一格上方悬停的位置。
fn perch(cell: [i32; 3]) -> Vec3 {
    Vec3::new(
        cell[0] as f32 + 0.5,
        cell[1] as f32 + 2.2,
        cell[2] as f32 + 0.5,
    )
}
