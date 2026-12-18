//! 运行一次规则调用期间，已成功的空间检查转为该周期独占的预留。
use mw_genome::{Climate, SiteView, Space};
use mw_husbandry::{HiveIo, PodIo};
use std::cell::Cell;

pub(super) struct Ports {
    pub free: Cell<u32>,
    pub medium: u32,
    pub power: u32,
}
impl Space for Ports {
    fn short_by(&self, need: &[(&str, u32)]) -> Vec<(String, u32)> {
        let n = need.iter().map(|pair| pair.1).sum::<u32>();
        if n > self.free.get() {
            return vec![("base:storage".into(), n - self.free.get())];
        }
        self.free.set(self.free.get() - n);
        vec![]
    }
}
impl SiteView for Ports {
    fn climate(&self) -> Climate {
        Climate { temp: 2, humid: 1 }
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "plain"
    }
}
impl HiveIo for Ports {
    fn site(&self) -> &dyn SiteView {
        self
    }
    fn space(&self) -> &dyn Space {
        self
    }
    fn power_w(&self) -> u32 {
        0
    }
}
impl PodIo for Ports {
    fn space(&self) -> &dyn Space {
        self
    }
    fn power_w(&self) -> u32 {
        self.power
    }
    fn take_medium(&mut self, _: &str, n: u32) -> bool {
        if n > self.medium {
            return false;
        }
        self.medium -= n;
        true
    }
}
