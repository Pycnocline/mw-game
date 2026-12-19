//! 记录场景服务外层互斥锁的竞争。只在首次获取失败时读取时钟。
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{LockResult, Mutex, MutexGuard, TryLockError};
use std::time::Instant;

/// 场景请求的会话锁诊断，计数不参与会话判定。
#[derive(Default)]
pub struct SceneLocks {
    total: AtomicU64,
    contended: AtomicU64,
    wait_ns: AtomicU64,
}

impl SceneLocks {
    /// 获取次数、首次未取得锁的次数、这些请求累计等待的纳秒数。
    pub fn snapshot(&self) -> (u64, u64, u64) {
        (
            self.total.load(Relaxed),
            self.contended.load(Relaxed),
            self.wait_ns.load(Relaxed),
        )
    }

    pub(super) fn acquire<'a, T>(&self, m: &'a Mutex<T>) -> LockResult<MutexGuard<'a, T>> {
        self.total.fetch_add(1, Relaxed);
        match m.try_lock() {
            Ok(guard) => Ok(guard),
            Err(TryLockError::Poisoned(e)) => Err(e),
            Err(TryLockError::WouldBlock) => {
                let start = Instant::now();
                let guard = m.lock()?;
                self.wait_ns
                    .fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                self.contended.fetch_add(1, Relaxed);
                Ok(guard)
            }
        }
    }
}
