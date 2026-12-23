//! 蓝图册：最多 16 张，按名称切换，保留原作者；选区保存可覆盖或另存。

use super::model::Blueprint;

/// 蓝图册容量。
pub const BOOK_CAPACITY: usize = 16;

/// 蓝图册错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookError {
    /// 已满 16 张。
    Full,
    /// 另存时名称已存在。
    NameTaken,
    /// 没有该名称。
    NotFound,
}

/// 保存方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveMode {
    /// 同名则覆盖，无同名则新增。
    Overwrite,
    /// 另存：名称必须未被占用。
    SaveAs,
}

/// 蓝图册。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlueprintBook {
    entries: Vec<Blueprint>,
    current: Option<usize>,
}

impl BlueprintBook {
    /// 空册。
    pub fn new() -> Self {
        Self::default()
    }

    /// 张数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 全部名称，按收纳顺序。
    pub fn names(&self) -> Vec<&str> {
        self.entries.iter().map(|b| b.name.as_str()).collect()
    }

    /// 保存蓝图；作者字段原样保留，不因保存者改变。
    pub fn save(&mut self, bp: Blueprint, mode: SaveMode) -> Result<(), BookError> {
        let found = self.entries.iter().position(|b| b.name == bp.name);
        match (found, mode) {
            (Some(_), SaveMode::SaveAs) => Err(BookError::NameTaken),
            (Some(i), SaveMode::Overwrite) => {
                self.entries[i] = bp;
                Ok(())
            }
            (None, _) if self.entries.len() >= BOOK_CAPACITY => Err(BookError::Full),
            (None, _) => {
                self.entries.push(bp);
                Ok(())
            }
        }
    }

    /// 按名称切换当前蓝图并返回它。
    pub fn switch(&mut self, name: &str) -> Result<&Blueprint, BookError> {
        let i = self
            .entries
            .iter()
            .position(|b| b.name == name)
            .ok_or(BookError::NotFound)?;
        self.current = Some(i);
        Ok(&self.entries[i])
    }

    /// 当前蓝图。
    pub fn current(&self) -> Option<&Blueprint> {
        self.current.map(|i| &self.entries[i])
    }

    /// 取一份给队伍共享的副本，作者仍是原作者。
    pub fn share(&self, name: &str) -> Result<Blueprint, BookError> {
        self.entries
            .iter()
            .find(|b| b.name == name)
            .cloned()
            .ok_or(BookError::NotFound)
    }
}
