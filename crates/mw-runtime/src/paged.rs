//! 系统的可选分页存档入口（#1239）。
//!
//! 大型系统把记录分到固定的页里，每页带单调修订。保存时只有修订变过的页会重新编码。
//! 存档格式见 [`mw_save::paged`]。

use crate::NameRemap;

/// 读档交回的一页：`(页键, 页修订, 页内容)`。系统须从读回的修订接着计数。
pub type SavedPage = (u64, u64, Vec<u8>);

/// 分页系统对外提供的内容。页键须稳定，页内任何会影响存档字节的改动都要换一个更大的修订；
/// 删掉后在同一页键重建也一样，不能从头计数。
pub trait PagedState {
    /// 当前全部在用页的 `(页键, 修订)`。
    fn pages(&self) -> Vec<(u64, u64)>;
    /// 不属于任何页的数据，每次都写进目录，应当很小。
    fn save_root(&self, slots: &NameRemap) -> Vec<u8>;
    /// 编码一页。句柄编号的处理同 [`crate::System::save_mapped`]。
    fn save_page(&self, key: u64, slots: &NameRemap) -> Vec<u8>;
}
