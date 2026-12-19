//! 小型工作线程池：两条队列，网格任务先于生成任务，因为玩家的编辑要尽快看到。

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

type Job = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Queues {
    urgent: VecDeque<Job>,
    normal: VecDeque<Job>,
    closed: bool,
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

    pub fn submit(&self, urgent: bool, job: impl FnOnce() + Send + 'static) {
        let (lock, wake) = &*self.shared;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        let list = if urgent { &mut q.urgent } else { &mut q.normal };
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
                if let Some(j) = q.urgent.pop_front().or_else(|| q.normal.pop_front()) {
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
