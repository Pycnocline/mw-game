//! 共享句柄：电网驱动拿走 `Box<dyn PowerClient>`，设备的主人（界面、容器、存档）
//! 通过同一个 `Arc<RwLock<T>>` 看到全部变化。持有 `Plant` 的宿主应在拆除设备时
//! 通过 [`crate::Site::remove_with`] 调用 `Plant::remove_client` 移除句柄；
//! 未传入移除回调时，`retire` 仍会把句柄置为静默，不再申请电或产生后续事件。

use mw_power::{LoadReq, Power, PowerClient};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

pub struct Handle<T> {
    pub unit: Arc<RwLock<T>>,
    retired: Arc<AtomicBool>,
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        Self {
            unit: self.unit.clone(),
            retired: self.retired.clone(),
        }
    }
}

impl<T> Handle<T> {
    pub fn new(unit: T) -> Self {
        Self {
            unit: Arc::new(RwLock::new(unit)),
            retired: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 方块拆掉：驱动里的客户端从此静默。
    pub fn retire(&self) {
        self.retired.store(true, Ordering::Relaxed);
    }

    pub fn retired(&self) -> bool {
        self.retired.load(Ordering::Relaxed)
    }
}

impl<T: PowerClient> PowerClient for Handle<T> {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        if self.retired() {
            return Vec::new();
        }
        self.unit
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .requests(now_ms)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        if self.retired() {
            return None;
        }
        self.unit
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .next_event_ms(now_ms)
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        if !self.retired() {
            self.unit
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .step(now_ms, granted);
        }
    }
}
