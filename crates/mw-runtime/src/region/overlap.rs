//! 在宿主里重叠执行互不共享状态的两个阶段，归还借用前必须等两边结束。

use super::SimPool;

impl SimPool {
    /// 池里只投递一个任务，调用线程执行本地闭包（可持有不能跨线程的资源）。
    /// 两个闭包不能相互等待。返回或传播异常前，池内任务及其子任务均已退出。
    pub fn overlap<T: Send, R>(
        &self,
        work: impl FnOnce() -> T + Send,
        local: impl FnOnce() -> R,
    ) -> (T, R) {
        let mut result = None;
        let displayed = self.0.in_place_scope(|scope| {
            scope.spawn(|_| result = Some(work()));
            local()
        });
        (result.expect("模拟池未返回任务结果"), displayed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{rc::Rc, thread};

    #[test]
    fn local_resources_stay_with_the_caller_and_writes_are_joined() {
        let owner = Rc::new(thread::current().id());
        let pool = SimPool::new(2).unwrap();
        let mut completed = 0;
        let (worker, output) = pool.overlap(
            || {
                completed = 1;
                thread::current().id()
            },
            || {
                assert_eq!(thread::current().id(), *owner);
                owner.clone()
            },
        );
        assert_ne!(worker, *output);
        assert_eq!(completed, 1);
    }
}
