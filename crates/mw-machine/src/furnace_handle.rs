use crate::furnace::Furnace;
use mw_power::{LoadReq, Power, PowerClient};

/// A shared furnace, so the caller can read it while the plant drives it.
#[derive(Clone)]
pub struct FurnaceHandle(pub std::rc::Rc<std::cell::RefCell<Furnace>>);

impl PowerClient for FurnaceHandle {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        self.0.borrow().requests(now)
    }
    fn next_event_ms(&self, now: u64) -> Option<u64> {
        self.0.borrow().next_event_ms(now)
    }
    fn step(&mut self, now: u64, granted: &[Power]) {
        self.0.borrow_mut().step(now, granted)
    }
}
