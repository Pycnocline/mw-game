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
        let workers = (0..threads.max(1))
            .map(|i| {
                let shared = Arc::clone(&shared);
                std::thread::Builder::new()
                    .name(format!("stream-{i}"))
                    .spawn(move || work(&shared))
                    .expect("无法创建工作线程")
            })
            .collect();
        Pool { shared, workers }
    }

    pub fn submit(&self, urgent: bool, job: impl FnOnce() + Send + 'static) {
        let (lock, wake) = &*self.shared;
        let mut q = lock.lock().expect("队列锁不应中毒");
        let list = if urgent { &mut q.urgent } else { &mut q.normal };
        list.push_back(Box::new(job));
        wake.notify_one();
    }
}

fn work(shared: &(Mutex<Queues>, Condvar)) {
    let (lock, wake) = shared;
    loop {
        let job = {
            let mut q = lock.lock().expect("队列锁不应中毒");
            loop {
                if let Some(j) = q.urgent.pop_front().or_else(|| q.normal.pop_front()) {
                    break Some(j);
                }
                if q.closed {
                    break None;
                }
                q = wake.wait(q).expect("队列锁不应中毒");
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
            let mut q = self.shared.0.lock().expect("队列锁不应中毒");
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
}
