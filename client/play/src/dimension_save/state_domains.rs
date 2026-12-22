//! 把活动维度各系统的状态取成字节，供开发工具逐刻比对。内容和写进存档的相同，但不碰磁盘。

use crate::game::VoxelGame;
use mw_save::{SaveError, StateStore};
use std::collections::BTreeMap;

/// 只留在内存里的存储。
#[derive(Default)]
struct Memory(BTreeMap<String, Vec<u8>>);

impl StateStore for Memory {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }

    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }

    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.0.remove(domain);
        Ok(())
    }
}

/// 调度记录：每个模块被调用了几次、不足一毫秒的余量。步长不同它就不同，和世界内容无关。
const SCHEDULE: &str = "runtime_local";

impl VoxelGame {
    /// 活动维度里每个系统的状态，键是存档域名。不含地形和玩家背包。
    ///
    /// 会更新分页存档的记账，所以只用在不再存档的游戏上，例如一份存档副本。
    pub fn state_domains(&mut self) -> Result<BTreeMap<String, Vec<u8>>, String> {
        let encoded = self.dim.encode_containers()?;
        let mut memory = Memory::default();
        let problems = self.dim.write_domains(&mut memory, &encoded);
        if !problems.is_empty() {
            return Err(problems.join("；"));
        }
        memory.0.remove(SCHEDULE);
        Ok(memory.0)
    }
}
