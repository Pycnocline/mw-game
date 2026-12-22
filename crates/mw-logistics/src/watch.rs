//! Wake-up calls from a store to the lines asleep on it.
//!
//! A line that cannot move anything sleeps until one of its ends changes. Going
//! to sleep puts its [`Bell`] on the list of both stores. A store that changes
//! empties its list, and each sleeping line's number goes into the schedule's
//! queue. Lines that are awake are not looked at, however many share the store.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

/// Numbers of the lines rung since the schedule last looked, in ring order.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    any: AtomicBool,
    ids: Mutex<Vec<usize>>,
}

impl Queue {
    fn lock(&self) -> MutexGuard<'_, Vec<usize>> {
        self.ids.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self, id: usize) {
        self.lock().push(id);
        self.any.store(true, Ordering::Release);
    }

    /// Moves the rung numbers onto the end of `out`.
    pub(crate) fn drain_into(&self, out: &mut Vec<usize>) {
        if self.any.load(Ordering::Acquire) && self.any.swap(false, Ordering::AcqRel) {
            out.append(&mut self.lock());
        }
    }

    /// Looks at the rung numbers without taking them.
    pub(crate) fn peek<R>(&self, read: impl FnOnce(&[usize]) -> R) -> R {
        read(&self.lock())
    }
}

/// One line's sleep state and the lists of the stores it waits for.
#[derive(Debug)]
pub(crate) struct Bell {
    asleep: AtomicBool,
    id: AtomicUsize,
    queue: Arc<Queue>,
    ends: [Watchers; 2],
    /// Whether the bell is on the list of each end. Waking through one end
    /// leaves it on the other, so that it is not put there a second time.
    listed: [AtomicBool; 2],
}

impl Bell {
    /// A bell for line `id`, which starts awake.
    pub(crate) fn new(id: usize, queue: &Arc<Queue>, ends: [Watchers; 2]) -> Arc<Self> {
        Arc::new(Self {
            asleep: AtomicBool::new(false),
            id: AtomicUsize::new(id),
            queue: queue.clone(),
            ends,
            listed: Default::default(),
        })
    }

    /// Moves the line one number down, after an earlier line was removed.
    pub(crate) fn renumber(&self) {
        self.id.fetch_sub(1, Ordering::Relaxed);
    }

    pub(crate) fn sleep(self: &Arc<Self>) {
        self.asleep.store(true, Ordering::Release);
        for (end, listed) in self.listed.iter().enumerate() {
            if !listed.swap(true, Ordering::AcqRel) {
                self.ends[end].add(self, end);
            }
        }
    }

    /// True when this call is the one that woke the line.
    pub(crate) fn wake(&self) -> bool {
        self.asleep.load(Ordering::Acquire) && self.asleep.swap(false, Ordering::AcqRel)
    }
}

#[derive(Debug, Default)]
struct List {
    any: AtomicBool,
    bells: Mutex<Vec<(Weak<Bell>, usize)>>,
}

/// The lines asleep on one store. It is wiring, not contents: a copy of the store
/// starts without any, and two stores compare equal whoever listens.
#[derive(Default)]
pub(crate) struct Watchers(Arc<List>);

impl Watchers {
    /// A handle to the same list.
    pub(crate) fn share(&self) -> Self {
        Self(self.0.clone())
    }

    fn lock(&self) -> MutexGuard<'_, Vec<(Weak<Bell>, usize)>> {
        self.0.bells.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn add(&self, bell: &Arc<Bell>, end: usize) {
        let mut bells = self.lock();
        // Before the list grows, forget bells whose schedule is gone. Room for
        // twice the living keeps the cost per bell constant.
        if bells.len() == bells.capacity() {
            bells.retain(|(b, _)| b.strong_count() > 0);
            let room = bells.len().max(4);
            bells.reserve_exact(room);
        }
        bells.push((Arc::downgrade(bell), end));
        self.0.any.store(true, Ordering::Release);
    }

    /// Tells every sleeping line that the store changed.
    pub(crate) fn ring(&self) {
        if !self.0.any.load(Ordering::Acquire) {
            return;
        }
        let mut bells = self.lock();
        self.0.any.store(false, Ordering::Release);
        for bell in bells
            .drain(..)
            .filter_map(|(b, end)| Some((b.upgrade()?, end)))
        {
            bell.0.listed[bell.1].store(false, Ordering::Release);
            if bell.0.wake() {
                bell.0.queue.push(bell.0.id.load(Ordering::Relaxed));
            }
        }
    }
}

impl Clone for Watchers {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Watchers {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Watchers {}

impl std::fmt::Debug for Watchers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} watchers", self.lock().len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_stay_bounded_when_lines_are_rebuilt_or_flap() {
        let (still, busy) = (Watchers::default(), Watchers::default());
        for _ in 0..1_000 {
            let queue = Arc::default();
            let bell = Bell::new(0, &queue, [still.share(), busy.share()]);
            for _ in 0..5 {
                bell.sleep();
                busy.ring();
                let mut rung = Vec::new();
                queue.drain_into(&mut rung);
                assert_eq!(rung, [0]);
            }
        }
        assert!(still.lock().len() <= 8 && busy.lock().is_empty());
    }
}
