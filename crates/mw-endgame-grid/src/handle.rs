//! 共享句柄：电网驱动拿走 `Box<dyn PowerClient>`，设备的主人（界面、容器、存档）
//! 通过同一个 `Rc<RefCell<T>>` 看到全部变化。方块拆掉后句柄置为退役，驱动里那一份
//! 就不再申请电，也没有后续事件，因为电网驱动没有移除客户端的接口。

use mw_power::{LoadReq, Power, PowerClient};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Handle<T> {
    pub unit: Rc<RefCell<T>>,
    retired: Rc<Cell<bool>>,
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
            unit: Rc::new(RefCell::new(unit)),
            retired: Rc::new(Cell::new(false)),
        }
    }

    /// 方块拆掉：驱动里的客户端从此静默。
    pub fn retire(&self) {
        self.retired.set(true);
    }

    pub fn retired(&self) -> bool {
        self.retired.get()
    }
}

impl<T: PowerClient> PowerClient for Handle<T> {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        if self.retired.get() {
            return Vec::new();
        }
        self.unit.borrow().requests(now_ms)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        if self.retired.get() {
            return None;
        }
        self.unit.borrow().next_event_ms(now_ms)
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        if !self.retired.get() {
            self.unit.borrow_mut().step(now_ms, granted);
        }
    }
}
