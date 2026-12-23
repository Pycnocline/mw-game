use crate::ground::{Truck, TRUCKS};
use crate::plan::Task;
use crate::site::{Haul, Outcome, Site, Stall};
use glam::{DVec3, Vec3};
use mw_coord::{delta3, Coord};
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

#[derive(Clone, Copy, Debug, Default)]
struct Drone {
    /// 相对工程仓那一格的位置。记相对值，工程仓在多远都一样准。
    pos: Vec3,
    task: Option<Task>,
    haul: Option<Haul>,
    loaded: bool,
    worked_ms: u32,
}

/// 一组飞行机和它们的任务队列。
#[derive(Debug, Default)]
pub struct Crew {
    home: [Coord; 3],
    drones: Vec<Drone>,
    trucks: Vec<Truck>,
    /// 上次工程车接不了的队首格子，免得每步重新寻路。
    refused: Option<[Coord; 3]>,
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
    pub fn order(&mut self, home: [Coord; 3], tasks: Vec<Task>) {
        if self.drones.is_empty() || self.home != home {
            self.cancel();
            self.home = home;
            let at = perch(home, home);
            self.drones = (0..DRONES)
                .map(|_| Drone {
                    pos: at,
                    ..Drone::default()
                })
                .collect();
            self.trucks = vec![Truck::default(); TRUCKS];
        }
        self.queue.extend(tasks);
        self.refused = None;
        self.rest_ms = 0;
    }

    /// 待命：空闲的飞行机向宿主领货，做完任务也不收起。
    pub fn set_standby(&mut self, standby: bool) {
        self.standby = standby;
    }

    /// 撤销全部任务，飞行机收回。
    pub fn cancel(&mut self) {
        self.drones.clear();
        self.trucks.clear();
        self.refused = None;
        self.queue.clear();
        self.stall = None;
        self.reported = None;
        self.rest_ms = 0;
        self.standby = false;
        self.haul_wait_ms = 0;
    }

    /// 当前工程仓位置；没有飞行机在外时返回 `None`。
    pub fn home(&self) -> Option<[Coord; 3]> {
        (!self.drones.is_empty()).then_some(self.home)
    }

    /// 还没做完的格数。
    pub fn remaining(&self) -> usize {
        let flying = self.drones.iter().filter(|d| d.task.is_some()).count();
        let driving = self.trucks.iter().filter(|t| t.task.is_some()).count();
        self.queue.len() + flying + driving
    }

    /// 还没做完的任务，正在施工的排在前面；存档用，读回后交给 [`Crew::order`]。
    pub fn pending(&self) -> Vec<Task> {
        let held = self.drones.iter().filter_map(|d| d.task);
        let driven = self.trucks.iter().filter_map(|t| t.task);
        held.chain(driven)
            .chain(self.queue.iter().copied())
            .collect()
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
    pub fn drones(&self) -> impl Iterator<Item = (DVec3, bool)> + '_ {
        self.drones
            .iter()
            .map(|d| (world(self.home, d.pos), d.worked_ms > 0))
    }

    /// 每辆停得下的工程车：位置与是否正在施工。
    pub fn trucks(&self) -> impl Iterator<Item = (DVec3, bool)> + '_ {
        let parked = self.trucks.iter().filter(|t| t.cell().is_some());
        parked.map(|t| (world(self.home, t.pos), t.worked_ms > 0))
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
        let at = perch(self.home, self.home);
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
        self.step_trucks(site);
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
                (Some(t), _) => perch(self.home, t.pos),
                (None, Some(h)) if d.loaded => perch(self.home, h.at),
                _ => perch(self.home, self.home),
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

    fn step_trucks(&mut self, site: &mut dyn Site) {
        for i in 0..self.trucks.len() {
            let taken = self.trucks.first().filter(|_| i > 0).and_then(Truck::cell);
            self.trucks[i].park(site, self.home, taken);
            if self.trucks[i].task.is_none() && self.rest_ms == 0 {
                if let Some(&task) = self.queue.front() {
                    if self.refused != Some(task.pos) {
                        if self.trucks[i].accept(site, task) {
                            self.queue.pop_front();
                        } else {
                            self.refused = Some(task.pos);
                        }
                    }
                }
            }
            if let Some(task) = self.trucks[i].step(STEP_MS) {
                self.finish(task, site.work(task));
            }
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

/// 在一格上方悬停的位置，相对工程仓 `home`。
fn perch(home: [Coord; 3], cell: [Coord; 3]) -> Vec3 {
    Vec3::from_array(delta3(cell, home).map(|v| v as f32)) + Vec3::new(0.5, 2.2, 0.5)
}

/// 相对工程仓的位置换成世界位置。
fn world(home: [Coord; 3], pos: Vec3) -> DVec3 {
    DVec3::from_array(home.map(|v| v as f64)) + pos.as_dvec3()
}
