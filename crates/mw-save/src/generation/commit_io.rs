//! 单代提交的落盘辅助：内容比对、临时文件写盘同步、改名、目录同步与桩版本提升。

use super::io::SaveIo;
use super::manifest::{FileRef, Manifest};
use super::names;
use crate::error::SaveError;
use crate::gens::{STUB, STUB_DIMS};
use std::collections::BTreeMap;

const STUB_FILE: &str = "world.txt";

/// 一次提交里“哪些文件真的变了”的记录：与上一代字节相同的不写新文件。
pub(super) struct Staging<'a, Io: SaveIo> {
    pub(super) io: &'a Io,
    pub(super) files: Vec<(String, Vec<u8>)>,
    pub(super) changed: bool,
}

impl<Io: SaveIo> Staging<'_, Io> {
    pub(super) fn same(&self, old: Option<&FileRef>, bytes: &[u8]) -> Result<bool, SaveError> {
        let Some(f) = old else { return Ok(false) };
        Ok(f.matches(bytes) && self.io.read(&f.name)? == bytes)
    }

    pub(super) fn add(&mut self, name: String, bytes: Vec<u8>) {
        self.files.push((name, bytes));
        self.changed = true;
    }

    pub(super) fn update<K: Ord>(
        &mut self,
        map: &mut BTreeMap<K, FileRef>,
        key: K,
        name: String,
        bytes: Vec<u8>,
    ) -> Result<(), SaveError> {
        if self.same(map.get(&key), &bytes)? {
            return Ok(());
        }
        map.insert(key, FileRef::of(name.clone(), &bytes));
        self.add(name, bytes);
        Ok(())
    }
}

/// 提交顺序：全部新文件写临时名并各自 fsync，改成最终名，同步目录；
/// 再写清单临时文件、fsync、改名、同步目录。清单改名之后新一代才存在。
pub(super) fn write_generation(
    io: &mut impl SaveIo,
    files: &[(String, Vec<u8>)],
    m: &Manifest,
) -> Result<(), SaveError> {
    let tmp = |n: &str| format!("{n}.tmp");
    for (name, bytes) in files {
        io.write_file(&tmp(name), bytes)?;
        io.fsync_file(&tmp(name))?;
    }
    for (name, _) in files {
        io.rename(&tmp(name), name)?;
    }
    io.fsync_dir()?;
    let mname = names::manifest_name(m.gen);
    io.write_file(&tmp(&mname), m.to_text().as_bytes())?;
    io.fsync_file(&tmp(&mname))?;
    io.rename(&tmp(&mname), &mname)?;
    io.fsync_dir()
}

/// 清单要出现额外维度之前，先把 `world.txt` 桩升到版本 3 并落盘。
pub(super) fn raise_stub(io: &mut impl SaveIo) -> Result<(), SaveError> {
    if io.len(STUB_FILE)?.is_none() || io.read(STUB_FILE)? != STUB.as_bytes() {
        return Ok(());
    }
    let tmp = format!("{STUB_FILE}.tmp");
    io.write_file(&tmp, STUB_DIMS.as_bytes())?;
    io.fsync_file(&tmp)?;
    io.replace(&tmp, STUB_FILE)?;
    io.fsync_dir()
}
