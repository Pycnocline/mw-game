//! 进入独占模拟线程的队列：玩家请求有界、满了就拒绝；内部控制消息（推进、存盘）优先出队；
//! 载入好的地形和玩家请求轮流出队，进服时成堆的地形不会把挖放挡在后面。

use super::state::SimRequest;
use crate::RequestError;
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard};

/// 玩家请求队列容量。超过时请求以 [`RequestError::Busy`] 返回，由客户端退避重试。
pub(super) const REQUEST_CAPACITY: usize = 256;

#[derive(Default)]
struct Inner {
    control: VecDeque<SimRequest>,
    requests: VecDeque<SimRequest>,
    terrain: VecDeque<SimRequest>,
    /// 上一条出队的是地形，下一条先让给玩家请求。
    terrain_went: bool,
    closed: bool,
}

impl Inner {
    fn pop(&mut self) -> Option<SimRequest> {
        if let Some(r) = self.control.pop_front() {
            return Some(r);
        }
        let terrain = !self.terrain.is_empty() && (!self.terrain_went || self.requests.is_empty());
        self.terrain_went = terrain;
        if terrain {
            self.terrain.pop_front()
        } else {
            self.requests.pop_front()
        }
    }
}

pub(super) struct Queue {
    inner: Mutex<Inner>,
    ready: Condvar,
    capacity: usize,
}

impl Queue {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::default(),
            ready: Condvar::new(),
            capacity,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 入队一条内部控制消息。不会与玩家请求竞争容量。已关闭时返回 `false`。
    pub(super) fn control(&self, request: SimRequest) -> bool {
        self.push(|inner| &mut inner.control, request)
    }

    /// 入队一块载入好的地形。不限容量，数量由待加载的上限约束，完成通知不会丢。
    /// 已关闭时返回 `false`。
    pub(super) fn terrain(&self, request: SimRequest) -> bool {
        self.push(|inner| &mut inner.terrain, request)
    }

    fn push(&self, lane: fn(&mut Inner) -> &mut VecDeque<SimRequest>, request: SimRequest) -> bool {
        let mut inner = self.lock();
        if inner.closed {
            return false;
        }
        lane(&mut inner).push_back(request);
        self.ready.notify_one();
        true
    }

    /// 入队一条玩家请求。队列满返回 `Busy`，已关闭返回 `Rejected`。不会阻塞。
    pub(super) fn request(&self, request: SimRequest) -> Result<(), RequestError> {
        let mut inner = self.lock();
        if inner.closed {
            return Err(RequestError::Rejected);
        }
        if inner.requests.len() >= self.capacity {
            return Err(RequestError::Busy);
        }
        inner.requests.push_back(request);
        self.ready.notify_one();
        Ok(())
    }

    /// 阻塞取下一条消息，次序见模块说明。关闭且排空后返回 `None`。
    pub(super) fn next(&self) -> Option<SimRequest> {
        let mut inner = self.lock();
        loop {
            if let Some(r) = inner.pop() {
                return Some(r);
            }
            if inner.closed {
                return None;
            }
            inner = self.ready.wait(inner).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub(super) fn close(&self) {
        self.lock().closed = true;
        self.ready.notify_all();
    }

    /// 模拟线程不再取了：关闭，并丢弃剩下的消息，等回复的一方立刻得到错误。
    fn abandon(&self) {
        let mut inner = self.lock();
        let left = std::mem::take(&mut *inner);
        inner.closed = true;
        drop(inner);
        drop(left);
    }
}

/// 由模拟线程拿着，线程结束时（包括崩溃）不让任何一方继续等它。
pub(super) struct Attended(pub(super) std::sync::Arc<Queue>);

impl Drop for Attended {
    fn drop(&mut self) {
        self.0.abandon();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::oneshot;

    fn roster_query() -> SimRequest {
        SimRequest::RosterQuery {
            ticket: [0; 32],
            reply: oneshot::channel().0,
        }
    }

    #[test]
    fn full_queue_is_busy_and_control_still_goes_first() {
        let q = Queue::new(2);
        assert!(q.request(roster_query()).is_ok());
        assert!(q.request(roster_query()).is_ok());
        assert_eq!(q.request(roster_query()).unwrap_err(), RequestError::Busy);
        assert!(q.control(SimRequest::Placements(std::sync::mpsc::channel().0)));
        assert!(matches!(q.next(), Some(SimRequest::Placements(_))));
        assert!(matches!(q.next(), Some(SimRequest::RosterQuery { .. })));
        q.close();
        assert!(matches!(q.next(), Some(SimRequest::RosterQuery { .. })));
        assert!(q.next().is_none());
        assert_eq!(
            q.request(roster_query()).unwrap_err(),
            RequestError::Rejected
        );
    }

    #[test]
    fn a_crashed_consumer_leaves_nobody_waiting() {
        let q = std::sync::Arc::new(Queue::new(2));
        let (reply, rx) = std::sync::mpsc::channel();
        assert!(q.control(SimRequest::Placements(reply)));
        let held = Attended(q.clone());
        let crash = std::thread::spawn(move || {
            let _held = held;
            panic!("故意崩溃");
        });
        assert!(crash.join().is_err());
        assert!(rx.recv().is_err(), "回复端没放开");
        assert!(!q.control(SimRequest::Placements(std::sync::mpsc::channel().0)));
    }

    #[test]
    fn terrain_and_requests_take_turns_behind_control() {
        let q = Queue::new(8);
        let terrain = || SimRequest::Placements(std::sync::mpsc::channel().0);
        for _ in 0..3 {
            assert!(q.terrain(terrain()));
        }
        for _ in 0..2 {
            q.request(roster_query()).unwrap();
        }
        let mut order = String::new();
        q.close();
        while let Some(r) = q.next() {
            order.push(match r {
                SimRequest::Placements(_) => 't',
                _ => 'r',
            });
        }
        assert_eq!(order, "trtrt");
        assert!(!q.terrain(terrain()), "关了还收地形");
    }
}
