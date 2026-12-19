//! 进入独占模拟线程的两条队列：玩家请求有界、满了就拒绝；内部控制消息（推进、存盘）优先出队。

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
    closed: bool,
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
        let mut inner = self.lock();
        if inner.closed {
            return false;
        }
        inner.control.push_back(request);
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

    /// 阻塞取下一条消息，控制消息优先。关闭且排空后返回 `None`。
    pub(super) fn next(&self) -> Option<SimRequest> {
        let mut inner = self.lock();
        loop {
            if let Some(r) = inner
                .control
                .pop_front()
                .or_else(|| inner.requests.pop_front())
            {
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
}
