//! 方块以外的世界状态：机器库存、燃料、物流标签表等。
//!
//! 本包不认识这些内容，只提供两件事：
//! - [`StateStore`]：按“域名”存取一段字节，整体换名写入，带校验，读不出时报错但不影响区块；
//! - [`Persist`]：由持有状态的包实现，说出自己的域名，把状态编成字节、再从字节还原。
//!
//! 持有者自己负责格式与版本（建议第一个字节写版本号），并且用名称而不是编号记物品，
//! 这样增删物品不会让旧存档错位。需要“每个方块一段”的状态用
//! [`crate::encode_entries`]。

use crate::checksum::{fast_checksum64, ChecksumAlgo};
use crate::error::SaveError;
use crate::region::checksum;
use crate::store::DirStore;
use std::fs;
use std::io::Write;

const MAGIC: &[u8; 4] = b"MWST";
const MAGIC_V2: &[u8; 4] = b"MWS2";

/// 一段命名状态的存放处。域名只能用小写字母、数字、`_` 和 `-`。
pub trait StateStore {
    /// 读一个域。从没存过返回 `None`。
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError>;
    /// 写一个域，写完即落盘。
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError>;
    /// 存储是否把每次提交当作不可变的一代（崩溃只会读到完整的上一代或新一代）。
    /// 是的话，调用方不必再靠双槽位换名来保证多个域之间的一致。
    fn immutable_generations(&self) -> bool {
        false
    }
    /// 删掉一个域，不存在不算错。只有代文件布局需要（旧域名不再使用时回收），默认什么都不做。
    fn remove_state(&mut self, _domain: &str) -> Result<(), SaveError> {
        Ok(())
    }
    /// 让之后的写入和删除合成一次提交。返回 `true` 表示本次调用开启了分组，
    /// 须原样交给 [`StateStore::end_group`]。没有分组能力或已在分组里时返回 `false`。
    fn begin_group(&mut self) -> bool {
        false
    }
    /// 结束 [`StateStore::begin_group`] 开启的分组：`commit` 为假时丢弃缓冲。
    fn end_group(&mut self, _opened: bool, _commit: bool) -> Result<(), SaveError> {
        Ok(())
    }
}

/// 持有可存档状态的对象实现它。
pub trait Persist {
    /// 域名，同一个存档里不能重复。
    fn domain(&self) -> &'static str;
    /// 当前状态。
    fn save_state(&self) -> Vec<u8>;
    /// 用存下的字节还原。格式不对返回说明，调用方当作“这一域读不出”处理。
    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String>;
}

/// 把每个对象的状态写进存储。返回写失败的域名和原因，其余照常写。
pub fn save_all(store: &mut dyn StateStore, items: &[&dyn Persist]) -> Vec<(String, SaveError)> {
    let mut failed = Vec::new();
    for it in items {
        if let Err(e) = store.write_state(it.domain(), &it.save_state()) {
            failed.push((it.domain().to_string(), e));
        }
    }
    failed
}

/// 从存储还原每个对象。没存过的域保持原样；读不出的域记进返回值，对象不变。
pub fn load_all(store: &mut dyn StateStore, items: &mut [&mut dyn Persist]) -> Vec<String> {
    let mut problems = Vec::new();
    for it in items.iter_mut() {
        let domain = it.domain();
        match store.read_state(domain) {
            Ok(None) => {}
            Ok(Some(bytes)) => {
                if let Err(e) = it.load_state(&bytes) {
                    problems.push(format!("{domain}：{e}"));
                }
            }
            Err(e) => problems.push(format!("{domain}：{e}")),
        }
    }
    problems
}

fn valid(domain: &str) -> bool {
    !domain.is_empty()
        && domain
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn encode(bytes: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(bytes);
    let sum = checksum(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    out
}

/// 编码为带 64 位分块快速校验和的状态文件 v2（`MWS2`）。
pub fn encode_v2(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + bytes.len() + 8);
    out.extend_from_slice(MAGIC_V2);
    out.push(ChecksumAlgo::Fast64.id());
    out.extend_from_slice(bytes);
    let sum = fast_checksum64(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    out
}

/// 解码状态文件，同时支持 v1（`MWST` + FNV-1a-32）与 v2（`MWS2` + Fast64）。
pub fn decode(file: &[u8]) -> Result<Vec<u8>, SaveError> {
    let bad = |what: &str| SaveError::Corrupt(format!("状态文件：{what}"));
    if file.len() >= 4 && &file[..4] == MAGIC_V2 {
        if file.len() < 13 {
            return Err(bad("v2 文件头不对"));
        }
        let (body, tail) = file.split_at(file.len() - 8);
        let algo = body[4];
        if algo != ChecksumAlgo::Fast64.id() {
            return Err(SaveError::Version(u32::from(algo)));
        }
        if fast_checksum64(body).to_le_bytes() != tail {
            return Err(bad("v2 校验不符"));
        }
        return Ok(body[5..].to_vec());
    }
    if file.len() < 8 || &file[..4] != MAGIC {
        return Err(bad("文件头不对"));
    }
    let (body, tail) = file.split_at(file.len() - 4);
    if checksum(body).to_le_bytes() != tail {
        return Err(bad("校验不符"));
    }
    Ok(body[4..].to_vec())
}

impl DirStore {
    /// 校验域文件，保留坏文件原名，不记告警，供迁移预检。
    pub fn read_state_checked(&self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        self.dim_requires_generational()?;
        if !valid(domain) {
            return Err(SaveError::Corrupt(format!("域名不合法：{domain}")));
        }
        if self.is_generational() {
            return self.gen_read_state(domain);
        }
        let path = self.dir().join(format!("state.{domain}.mws"));
        let file = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        decode(&file).map(Some)
    }
}

impl StateStore for DirStore {
    fn immutable_generations(&self) -> bool {
        self.is_generational()
    }

    fn begin_group(&mut self) -> bool {
        if !self.is_generational() || self.in_batch() {
            return false;
        }
        self.begin_batch();
        true
    }

    fn end_group(&mut self, opened: bool, commit: bool) -> Result<(), SaveError> {
        if !opened {
            return Ok(());
        }
        if !commit {
            self.abort_batch();
            return Ok(());
        }
        self.commit_batch()
    }

    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.ensure_writable()?;
        if self.is_generational() {
            return self.gen_remove_state(domain);
        }
        Ok(())
    }

    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        let result = self.read_state_checked(domain);
        if !self.is_generational() && valid(domain) {
            if let Err(e @ SaveError::Corrupt(_)) = &result {
                self.note_problem(format!("{domain}：{e}"));
                if !self.readonly {
                    let path = self.dir().join(format!("state.{domain}.mws"));
                    let _ = fs::rename(&path, path.with_extension("corrupt"));
                }
            }
        }
        result
    }

    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.ensure_writable()?;
        self.dim_requires_generational()?;
        if !valid(domain) {
            return Err(SaveError::Corrupt(format!("域名不合法：{domain}")));
        }
        if self.is_generational() {
            return self.gen_write_state(domain, bytes);
        }
        let path = self.dir().join(format!("state.{domain}.mws"));
        let tmp = path.with_extension(format!("tmp{}", std::process::id()));
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&encode(bytes))?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, path)?;
        Ok(())
    }
}
