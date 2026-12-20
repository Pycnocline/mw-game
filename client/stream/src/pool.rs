//! 小型工作线程池：三级队列（`interactive > urgent > normal`）加公平配额。
//! 玩家编辑走 `interactive` 保证即时响应；`urgent` 连续执行达配额后让出一次给 `normal`，
//! 避免后台光照/网格饿死区块生成。

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

type Job = Box<dyn FnOnce() + Send>;

/// 连续执行多少个 `urgent` 任务后让出一次机会给 `normal`。
const URGENT_QUOTA: usize = 4;

/// 后台任务优先级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    /// 玩家直接编辑引发的网格重建，最高优先且不受 `urgent` 配额限制。
    Interactive,
    /// 流式光照与初始/LOD 网格任务。
    Urgent,
    /// 地形生成等常规后台任务。
    Normal,
}

#[derive(Default)]
struct Queues {
    interactive: VecDeque<Job>,
    urgent: VecDeque<Job>,
    normal: VecDeque<Job>,
    urgent_streak: usize,
    closed: bool,
}

impl Queues {
    fn pop_next(&mut self) -> Option<Job> {
        if let Some(j) = self.interactive.pop_front() {
            return Some(j);
        }
        if !self.urgent.is_empty() && (self.normal.is_empty() || self.urgent_streak < URGENT_QUOTA)
        {
            self.urgent_streak += 1;
            return self.urgent.pop_front();
        }
        if let Some(j) = self.normal.pop_front() {
            self.urgent_streak = 0;
            return Some(j);
        }
        if let Some(j) = self.urgent.pop_front() {
            self.urgent_streak = 0;
            return Some(j);
        }
        None
    }
}

pub struct Pool {
    shared: Arc<(Mutex<Queues>, Condvar)>,
    workers: Vec<JoinHandle<()>>,
}

impl Pool {
    pub fn new(threads: usize) -> Self {
        let shared: Arc<(Mutex<Queues>, Condvar)> = Arc::default();
        let target = threads.max(1);
        let mut workers = Vec::with_capacity(target);
        for i in 0..target {
            let shared = Arc::clone(&shared);
            match std::thread::Builder::new()
                .name(format!("stream-{i}"))
                .spawn(move || work(&shared))
            {
                Ok(handle) => workers.push(handle),
                Err(err) => {
                    eprintln!("无法创建工作线程 stream-{i}：{err}");
                    if workers.is_empty() {
                        panic!("无法创建任何流式工作线程：{err}");
                    }
                    break;
                }
            }
        }
        Pool { shared, workers }
    }

    /// 由系统成功启动的工作线程数。
    pub fn threads(&self) -> usize {
        self.workers.len()
    }

    pub fn submit(&self, urgent: bool, job: impl FnOnce() + Send + 'static) {
        let prio = if urgent {
            Priority::Urgent
        } else {
            Priority::Normal
        };
        self.submit_with(prio, job);
    }

    /// 按指定优先级提交任务。
    pub fn submit_with(&self, prio: Priority, job: impl FnOnce() + Send + 'static) {
        let (lock, wake) = &*self.shared;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        let list = match prio {
            Priority::Interactive => &mut q.interactive,
            Priority::Urgent => &mut q.urgent,
            Priority::Normal => &mut q.normal,
        };
        list.push_back(Box::new(job));
        wake.notify_one();
    }
}

fn work(shared: &(Mutex<Queues>, Condvar)) {
    let (lock, wake) = shared;
    loop {
        let job = {
            let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(j) = q.pop_next() {
                    break Some(j);
                }
                if q.closed {
                    break None;
                }
                q = wake.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        };
        match job {
            Some(j) => j(),
            None => return,
        }
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        {
            let mut q = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
            q.closed = true;
            q.interactive.clear();
            q.urgent.clear();
            q.normal.clear();
        }
        self.shared.1.notify_all();
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn runs_every_job_and_urgent_goes_first() {
        let pool = Pool::new(1);
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let (tx, rx) = mpsc::channel();
        // 占住唯一的工作线程，再排入两条队列。
        pool.submit(false, move || {
            let _ = gate_rx.recv();
        });
        for n in 0..3 {
            let tx = tx.clone();
            pool.submit(false, move || tx.send(("normal", n)).unwrap());
        }
        let tx2 = tx.clone();
        pool.submit(true, move || tx2.send(("urgent", 0)).unwrap());
        gate_tx.send(()).unwrap();
        let got: Vec<_> = (0..4).map(|_| rx.recv().unwrap()).collect();
        assert_eq!(got[0], ("urgent", 0));
        assert_eq!(got[1..], [("normal", 0), ("normal", 1), ("normal", 2)]);
    }

    #[test]
    fn interactive_beats_urgent_and_urgent_quota_yields_to_normal() {
        let pool = Pool::new(1);
        let (entered_tx, entered_rx) = mpsc::channel::<()>();
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let (tx, rx) = mpsc::channel();
        pool.submit_with(Priority::Normal, move || {
            entered_tx.send(()).unwrap();
            let _ = gate_rx.recv();
        });
        // 等待工作线程真正占住后再排入后续三级队列，避免测试竞态。
        entered_rx.recv().unwrap();
        for n in 0..2 {
            let tx = tx.clone();
            pool.submit_with(Priority::Normal, move || tx.send(("normal", n)).unwrap());
        }
        for n in 0..6 {
            let tx = tx.clone();
            pool.submit_with(Priority::Urgent, move || tx.send(("urgent", n)).unwrap());
        }
        let tx_i = tx.clone();
        pool.submit_with(Priority::Interactive, move || {
            tx_i.send(("interactive", 0)).unwrap()
        });
        gate_tx.send(()).unwrap();
        let got: Vec<_> = (0..9).map(|_| rx.recv().unwrap()).collect();
        assert_eq!(got[0], ("interactive", 0));
        assert_eq!(
            got[1..6],
            [
                ("urgent", 0),
                ("urgent", 1),
                ("urgent", 2),
                ("urgent", 3),
                ("normal", 0),
            ]
        );
        assert_eq!(got[6..], [("urgent", 4), ("urgent", 5), ("normal", 1)]);
    }

    #[test]
    fn drop_joins_workers() {
        let pool = Pool::new(3);
        let (tx, rx) = mpsc::channel();
        for n in 0..20 {
            let tx = tx.clone();
            pool.submit(false, move || tx.send(n).unwrap());
        }
        let mut seen: Vec<i32> = (0..20).map(|_| rx.recv().unwrap()).collect();
        seen.sort();
        assert_eq!(seen, (0..20).collect::<Vec<_>>());
        drop(pool);
    }

    #[test]
    fn pool_recovers_from_poisoned_mutex_on_submit_and_drop() {
        let pool = Pool::new(2);
        let shared = Arc::clone(&pool.shared);
        let poisoner = std::thread::spawn(move || {
            let _guard = shared.0.lock().unwrap();
            panic!("intentional poison");
        });
        assert!(poisoner.join().is_err());
        assert!(pool.shared.0.is_poisoned());
        let (tx, rx) = mpsc::channel();
        pool.submit(true, move || tx.send(42).unwrap());
        assert_eq!(rx.recv().unwrap(), 42);
        drop(pool);
    }
}
