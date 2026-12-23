//! 后台写盘（设计见 `docs/design/foundation/save-pipeline.md` 第 5 节）。
//!
//! 主线程只做轻量交接：把脏区块的 `Arc<Chunk>`、已序列化的域字节交给 [`Saver`]。区块 RLE 编码、
//! 区域合并、写文件、fsync 和提交清单都在写盘线程里完成，那里独占代文件存储。
//!
//! - [`Pending`]：全部未提交脏区块的唯一事实来源，每次写入带单调序号，提交成功后只清序号相符的项。
//! - [`SaveBatch`] / [`Receipt`]：交给写盘线程的不可变批次与提交回执。
//! - [`Saver`]：主线程侧协调者，负责 `kick`（非阻塞）、`barrier`（等落盘）、失败重试与软硬背压。
//! - [`RegionReader`] / [`BackgroundSource`]：读侧，先查 `Pending`，再读最新已提交一代，不被写盘挡住。
//!
//! 本模块只依赖 `mw-world` 与本包的代文件层，不改存档字节格式。

mod batch;
mod dims;
mod limits;
mod pending;
mod reader;
mod saver;
mod writer;

pub use batch::{Committed, Receipt, SaveBatch};
pub use dims::{DimAck, DimBatch};
pub use limits::SaveLimits;
pub use pending::Pending;
pub use reader::{BackgroundSource, RegionReader};
pub use saver::{Kick, Saver};
pub use writer::SaveWriter;
