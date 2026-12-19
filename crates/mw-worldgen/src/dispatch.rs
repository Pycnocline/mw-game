//! 宿主可插拔的工作派发接口。生成器本身不创建线程，由调用方决定串行或并行执行。

/// 将一批互不依赖的工作切片派发执行；实现需对每个元素恰好调用一次 `f`。
pub trait WorkDispatch {
    fn for_each<T: Send>(&self, items: &mut [T], f: impl Fn(&mut T) + Sync + Send);
}

/// 串行派发：按切片顺序在当前线程逐个执行。
pub struct SerialDispatch;

impl WorkDispatch for SerialDispatch {
    fn for_each<T: Send>(&self, items: &mut [T], f: impl Fn(&mut T) + Sync + Send) {
        for item in items {
            f(item);
        }
    }
}
