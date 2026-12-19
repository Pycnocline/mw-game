//! 内存里的故障注入 I/O：区分“当前可见”和“崩溃后仍在”的状态，供崩溃一致性测试使用。

use super::io::SaveIo;
use crate::error::SaveError;
use std::collections::BTreeMap;

/// 崩溃后恢复出的磁盘状态，如何处理“目录项已持久但内容没 fsync”的文件。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tear {
    /// 内容丢光，留下空文件。
    Empty,
    /// 只留下一半内容（撕裂写入）。
    Half,
}

/// 可在第 `k` 次修改类操作处崩溃的内存目录。
///
/// 模型：目录项（名字到文件编号）和文件内容各有“易失”与“已持久”两份。`fsync_file` 持久化内容，
/// `fsync_dir` 持久化当前全部目录项。崩溃后只剩已持久的目录项，内容取已 fsync 的版本。
#[derive(Clone, Default)]
pub struct FaultIo {
    dir: BTreeMap<String, u32>,
    content: BTreeMap<u32, Vec<u8>>,
    dur_dir: BTreeMap<String, u32>,
    dur_content: BTreeMap<u32, Vec<u8>>,
    next_id: u32,
    ops: usize,
    crash_at: Option<usize>,
    crashed: bool,
    log: Vec<&'static str>,
}

impl FaultIo {
    /// 空目录，不崩溃。
    pub fn new() -> Self {
        Self::default()
    }

    /// 让第 `k` 次修改类操作（从 0 数）之前发生崩溃：该操作及之后全部失败且无效。
    pub fn crash_at(&mut self, k: usize) {
        self.crash_at = Some(k);
    }

    /// 已执行的修改类操作数。无崩溃跑一遍可得到操作总数。
    pub fn ops(&self) -> usize {
        self.ops
    }

    /// 已执行的修改类操作名，按顺序。
    pub fn log(&self) -> &[&'static str] {
        &self.log
    }

    /// 是否已经崩溃。
    pub fn crashed(&self) -> bool {
        self.crashed
    }

    /// 崩溃后重启：得到只含已持久状态的新目录，不再注入崩溃。
    pub fn restart(&self, tear: Tear) -> FaultIo {
        let mut out = FaultIo {
            next_id: self.next_id,
            ..FaultIo::default()
        };
        for (name, id) in &self.dur_dir {
            let bytes = match (self.dur_content.get(id), self.content.get(id)) {
                (Some(b), _) => b.clone(),
                (None, Some(b)) if tear == Tear::Half => b[..b.len() / 2].to_vec(),
                _ => Vec::new(),
            };
            out.dir.insert(name.clone(), *id);
            out.dur_dir.insert(name.clone(), *id);
            out.content.insert(*id, bytes.clone());
            out.dur_content.insert(*id, bytes);
        }
        out
    }

    fn step(&mut self, kind: &'static str) -> Result<(), SaveError> {
        if self.crashed || self.crash_at == Some(self.ops) {
            self.crashed = true;
            return Err(SaveError::Corrupt("注入的崩溃".into()));
        }
        self.ops += 1;
        self.log.push(kind);
        Ok(())
    }

    fn id_of(&self, name: &str) -> Result<u32, SaveError> {
        self.dir
            .get(name)
            .copied()
            .ok_or_else(|| SaveError::Io(std::io::ErrorKind::NotFound.into()))
    }
}

impl SaveIo for FaultIo {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        Ok(self.dir.keys().cloned().collect())
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        Ok(self.content[&self.id_of(name)?].clone())
    }

    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        Ok(self.dir.get(name).map(|id| self.content[id].len() as u64))
    }

    fn write_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.step("write_file")?;
        let id = self.next_id;
        self.next_id += 1;
        self.dir.insert(name.to_string(), id);
        self.content.insert(id, bytes.to_vec());
        Ok(())
    }

    fn fsync_file(&mut self, name: &str) -> Result<(), SaveError> {
        self.step("fsync_file")?;
        let id = self.id_of(name)?;
        self.dur_content.insert(id, self.content[&id].clone());
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        self.step("rename")?;
        let id = self.id_of(from)?;
        if self.dir.contains_key(to) {
            return Err(SaveError::Corrupt(format!("改名目标已存在：{to}")));
        }
        self.dir.remove(from);
        self.dir.insert(to.to_string(), id);
        Ok(())
    }

    fn replace(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        self.step("replace")?;
        let id = self.id_of(from)?;
        self.dir.remove(from);
        self.dir.insert(to.to_string(), id);
        Ok(())
    }

    fn remove(&mut self, name: &str) -> Result<(), SaveError> {
        self.step("remove")?;
        self.dir.remove(name);
        Ok(())
    }

    fn fsync_dir(&mut self) -> Result<(), SaveError> {
        self.step("fsync_dir")?;
        self.dur_dir = self.dir.clone();
        Ok(())
    }
}
