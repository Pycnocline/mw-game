//! 离线预演：把工厂拍成一份只读快照，在另一处用**同一套工业规则**往后推演。
//!
//! 宿主用 [`capture`] 把运行中的 `mw-factory-host` 状态拍成 [`Snapshot`]；网页（编成
//! WebAssembly）用 [`Rehearsal`] 装回来，可以先加一张订单或换配方，再推进若干小时，
//! 读 [`Report`]。快照是单向的：这里没有任何写回宿主的接口。
//!
//! 预演与上线后的实际结果可能不同：其间别人改了工厂，快照之外的地形（例如太阳能板
//! 上方的遮挡）没有带上，管道里在途的货不计入库存合计。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod capture;
mod change;
mod report;
mod sim;
mod snapshot;

pub use capture::{block_table, capture, Capture};
pub use change::Change;
pub use report::{MachineRow, Report};
pub use sim::{catalog, Rehearsal};
pub use snapshot::{BlockInfo, ChestSnap, ChunkRuns, Slot, Snapshot};
