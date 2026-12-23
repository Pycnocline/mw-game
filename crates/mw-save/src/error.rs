use std::fmt;

/// 存档层的错误。
#[derive(Debug)]
pub enum SaveError {
    /// 底层文件读写失败，原样保留 `std::io::Error`。
    Io(std::io::Error),
    /// 文件内容损坏或不完整。
    Corrupt(String),
    /// 存档格式和本程序不同（更新，或坐标还是旧的 32 位写法），不能读。
    Version(u32),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "读写存档失败：{e}"),
            SaveError::Corrupt(what) => write!(f, "存档已损坏：{what}"),
            SaveError::Version(v) => write!(f, "存档版本 {v} 与本程序不同，读不了"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<std::io::Error> for SaveError {
    fn from(e: std::io::Error) -> Self {
        SaveError::Io(e)
    }
}
