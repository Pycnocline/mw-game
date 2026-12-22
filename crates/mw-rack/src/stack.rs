//! 叠放：同一列连续的机柜方块从下往上每 [`MAX_HEIGHT`](crate::MAX_HEIGHT) 格合成一个机柜。
//!
//! 放置或拆除后按这条规则重算所在的那一列即可；插槽内容跟着方块走，所以拆掉一格只带走
//! 那一格的设备，其余自动重新合并。

use crate::MAX_HEIGHT;

/// 某一格所属的机柜。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    /// 最下面一格在这一列连续方块里的序号（从 0 起）。
    pub base: usize,
    /// 这个机柜有几格，1 至 3。
    pub height: usize,
}

/// 一列连续 `run` 格机柜里，从下往上第 `index` 格属于哪个机柜。`index` 越界时返回 `None`。
pub fn stack_of(run: usize, index: usize) -> Option<Stack> {
    (index < run).then(|| {
        let base = index - index % MAX_HEIGHT;
        Stack {
            base,
            height: (run - base).min(MAX_HEIGHT),
        }
    })
}
