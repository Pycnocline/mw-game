//! 世界级事件入口：待读事件计数、安全边界存档与宿主发布。

use super::World;
use crate::context::Event;
use crate::persist::save_world;
use crate::{SaveError, StateStore};

impl World {
    /// 仍在保留期内、读档后会丢失的事件数。事件是短期通知，不进存档。
    pub fn pending_events(&self) -> usize {
        self.incoming.len()
    }

    /// 其中存档前要等它送达的事件数：不算没有系统会读的类型，丢了它们结果不变。
    ///
    /// 一种事件过期时没有任何系统读过，就认为没有系统会读，直到以后有系统读到。
    /// 头一次出现的类型还不知道，先算要等。
    pub fn awaited_events(&self) -> usize {
        let heard = |ev: &&Event| !self.unheard.contains(&ev.type_id);
        self.incoming.iter().filter(heard).count()
    }

    /// 只在安全边界存档：有要等送达的事件（见 [Self::awaited_events]）时返回
    /// [SaveError::PendingEvents]，保证存读档与连续运行不会在事件投递上产生分歧。
    /// 再推进一步事件就会送达或过期。`save` 则直接丢弃这些通知。
    pub fn save_at_boundary(&self, store: &mut dyn StateStore) -> Result<(), SaveError> {
        match self.awaited_events() {
            0 => save_world(self, store),
            count => Err(SaveError::PendingEvents { count }),
        }
    }

    /// 由宿主发布一条已提交的世界事件（如 [crate::BlockPlaced]）。
    /// 订阅者在下一次运行时按发布顺序读到，来源固定为 `base:world`。
    pub fn publish<T: Send + Sync + 'static>(&mut self, value: T) {
        self.next_seq += 1;
        self.incoming.push(Event {
            seq: self.next_seq,
            emitted_at: self.now_ms,
            source: "base:world",
            type_id: std::any::TypeId::of::<T>(),
            value: Box::new(value),
            read: std::sync::atomic::AtomicBool::new(false),
        });
    }
}
