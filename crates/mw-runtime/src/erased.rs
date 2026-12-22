//! 把具体系统类型擦除成调度器持有的对象。
use crate::context::Value;
use crate::paged::{PagedState, SavedPage};
use crate::system::{System, Wake};
use crate::Context;

pub(crate) trait Erased: Send + Sync {
    fn system_mut(&mut self) -> &mut dyn std::any::Any;
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake;
    fn preflight_command(&self, player: u64, now: u64, payload: &[u8]) -> Result<(), String>;
    fn command_as(&mut self, player: u64, now: u64, payload: &[u8]) -> Result<Vec<u8>, String>;
    fn wake_after_command(&self, now: u64) -> Option<Wake>;
    fn steady_span(&self, ctx: &crate::SteadyContext<'_>) -> Option<crate::SteadySpan>;
    fn steady_after(&self, ctx: &crate::SteadyContext<'_>, ms: u64) -> Option<Box<dyn Erased>>;
    fn snapshot(&self) -> Box<Value>;
    fn refresh_snapshot(&mut self, previous: &mut Value);
    fn upstream_replaced(&mut self);
    fn save(&self) -> Vec<u8>;
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Box<dyn Erased>, String>;
    fn save_mapped(&self, slots: &crate::NameRemap) -> Vec<u8>;
    fn restore_mapped(
        &self,
        version: u32,
        bytes: &[u8],
        remap: &crate::NameRemap,
    ) -> Result<Box<dyn Erased>, String>;
    fn paged(&self) -> Option<&dyn PagedState>;
    fn restore_paged(
        &self,
        version: u32,
        root: &[u8],
        pages: &[SavedPage],
        remap: &crate::NameRemap,
    ) -> Result<Box<dyn Erased>, String>;
}

impl<T: System> Erased for T {
    fn system_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        System::tick(self, ctx)
    }
    fn preflight_command(&self, player: u64, now: u64, payload: &[u8]) -> Result<(), String> {
        System::preflight_command(self, player, now, payload)
    }
    fn command_as(&mut self, player: u64, now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        System::command_as(self, player, now, payload)
    }
    fn wake_after_command(&self, now: u64) -> Option<Wake> {
        System::wake_after_command(self, now)
    }
    fn steady_span(&self, ctx: &crate::SteadyContext<'_>) -> Option<crate::SteadySpan> {
        System::steady_span(self, ctx)
    }
    fn steady_after(&self, ctx: &crate::SteadyContext<'_>, ms: u64) -> Option<Box<dyn Erased>> {
        let next = System::steady_after(self, ctx, ms)?;
        if next.name() != self.name() || next.version() != self.version() {
            return None;
        }
        Some(Box::new(next))
    }
    fn snapshot(&self) -> Box<Value> {
        Box::new(System::snapshot(self))
    }
    fn refresh_snapshot(&mut self, previous: &mut Value) {
        let previous = previous
            .downcast_mut::<T::Snapshot>()
            .expect("系统快照类型不变");
        System::refresh_snapshot(self, previous);
    }
    fn upstream_replaced(&mut self) {
        System::upstream_replaced(self);
    }
    fn save(&self) -> Vec<u8> {
        System::save(self)
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Box<dyn Erased>, String> {
        let next = System::restore(self, version, bytes)?;
        if next.name() != self.name() || next.version() != self.version() {
            return Err("还原后系统的标识或版本变化".into());
        }
        Ok(Box::new(next))
    }
    fn save_mapped(&self, slots: &crate::NameRemap) -> Vec<u8> {
        System::save_mapped(self, slots)
    }
    fn restore_mapped(
        &self,
        version: u32,
        bytes: &[u8],
        remap: &crate::NameRemap,
    ) -> Result<Box<dyn Erased>, String> {
        let next = System::restore_mapped(self, version, bytes, remap)?;
        if next.name() != self.name() || next.version() != self.version() {
            return Err("还原后系统的标识或版本变化".into());
        }
        Ok(Box::new(next))
    }
    fn paged(&self) -> Option<&dyn PagedState> {
        System::paged(self)
    }
    fn restore_paged(
        &self,
        version: u32,
        root: &[u8],
        pages: &[SavedPage],
        remap: &crate::NameRemap,
    ) -> Result<Box<dyn Erased>, String> {
        let next = System::restore_paged(self, version, root, pages, remap)?;
        if next.name() != self.name() || next.version() != self.version() {
            return Err("还原后系统的标识或版本变化".into());
        }
        Ok(Box::new(next))
    }
}
