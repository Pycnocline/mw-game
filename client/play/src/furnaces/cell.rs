//! 熔炉的共享句柄：写入经守卫，放开时若动过内容就把自己登记进唤醒名单。
//!
//! 熔炉的内容可以被窗口、动作、拆除和测试从任何地方改，所以唤醒挂在写锁上，
//! 调用方不必记得通知；[`super::Furnaces`] 每步只看名单上的和还没停下来的熔炉。

use crate::furnaces::Furnace;
use mw_items::{ItemRegistry, RecipeRegistry};
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{
    Arc, LockResult, Mutex, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockResult,
    Weak,
};

/// 窗口与模拟钩子共用的熔炉句柄。
pub type SharedFurnace = Arc<FurnaceCell>;

/// 等着重新推进的熔炉，由写守卫填入、模拟步取走。
pub(crate) type WakeList = Arc<Mutex<Vec<Weak<FurnaceCell>>>>;

/// 一座熔炉的锁与休眠标志。读写方式与 `RwLock` 相同。
#[derive(Debug)]
pub struct FurnaceCell {
    state: RwLock<Furnace>,
    /// 已在唤醒名单或推进名单里。只在持有写锁时改，保证每座熔炉至多登记一次。
    awake: AtomicBool,
    /// 方块已被拆掉或换成别的记录，不再推进。
    retired: AtomicBool,
    wakes: WakeList,
    me: Weak<FurnaceCell>,
}

impl FurnaceCell {
    pub(crate) fn new(furnace: Furnace, wakes: &WakeList) -> SharedFurnace {
        Arc::new_cyclic(|me| Self {
            state: RwLock::new(furnace),
            awake: AtomicBool::new(false),
            retired: AtomicBool::new(false),
            wakes: wakes.clone(),
            me: me.clone(),
        })
    }

    /// 只读，不唤醒。
    pub fn read(&self) -> LockResult<RwLockReadGuard<'_, Furnace>> {
        self.state.read()
    }

    /// 只读，锁被占用时立即返回。
    pub fn try_read(&self) -> TryLockResult<RwLockReadGuard<'_, Furnace>> {
        self.state.try_read()
    }

    /// 可写。守卫放开时，若可变地借出过内容就唤醒这座熔炉。
    pub fn write(&self) -> LockResult<FurnaceWrite<'_>> {
        let guard = |state| FurnaceWrite {
            cell: self,
            state,
            touched: false,
        };
        match self.state.write() {
            Ok(g) => Ok(guard(g)),
            Err(e) => Err(PoisonError::new(guard(e.into_inner()))),
        }
    }

    /// 让下一步重新推进这座熔炉。调用方须持有写锁。
    fn wake(&self) {
        if !self.awake.swap(true, Relaxed) {
            self.wakes
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(self.me.clone());
        }
    }

    /// 内容没动但外部条件变了（例如堆叠上限）时唤醒。
    pub(crate) fn rouse(&self) {
        let _held = self.state.write().unwrap_or_else(|e| e.into_inner());
        self.wake();
    }

    pub(crate) fn retire(&self) {
        self.retired.store(true, Relaxed);
    }

    /// 推进一步，返回（内容是否变化，之后是否仍要逐步推进）。
    ///
    /// 熄着火且这一步毫无变化时，规则只看槽位、配方和堆叠上限，与步长无关，
    /// 所以再推进多久结果都一样，可以睡到下次写入。
    pub(crate) fn advance(
        &self,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        dt_ms: u64,
    ) -> (bool, bool) {
        if self.retired.load(Relaxed) {
            return (false, false);
        }
        let mut f = self.state.write().unwrap_or_else(|e| e.into_inner());
        let changed = f.step(items, recipes, dt_ms);
        let stay = changed || f.fuel_left_ms > 0;
        self.awake.store(stay, Relaxed);
        (changed, stay)
    }
}

/// 熔炉的写守卫。
#[derive(Debug)]
pub struct FurnaceWrite<'a> {
    cell: &'a FurnaceCell,
    state: RwLockWriteGuard<'a, Furnace>,
    touched: bool,
}

impl Deref for FurnaceWrite<'_> {
    type Target = Furnace;

    fn deref(&self) -> &Furnace {
        &self.state
    }
}

impl DerefMut for FurnaceWrite<'_> {
    fn deref_mut(&mut self) -> &mut Furnace {
        self.touched = true;
        &mut self.state
    }
}

impl Drop for FurnaceWrite<'_> {
    // 先登记再放锁（字段在此之后才析构），推进与登记因此不会交错。
    fn drop(&mut self) {
        if self.touched {
            self.cell.wake();
        }
    }
}
