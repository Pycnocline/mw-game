//! 持久名称表的只读入口。

use super::World;
use crate::NameRemap;

impl World {
    /// 持久名称表中某种类的名称，按存档槽位排列，含本次未装配的条目。
    /// 没读过档时为空；保存时新名称只追加在尾部。
    pub fn persisted_names(&self, kind: &str) -> Option<&[String]> {
        Some(self.persisted_tables.get(kind)?.names())
    }

    /// 最近一次读档产生的“存档槽位到当前句柄”转换，没读过档时为空转换。
    pub fn name_remap(&self) -> NameRemap {
        NameRemap::build(&self.persisted_tables, &self.registry)
    }
}
