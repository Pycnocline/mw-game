//! 把打成一个归档的资源解到目录里。
//!
//! 资源有一万多个小文件，安卓的原生接口列不出子目录，所以安装包里只放一个归档。

use std::{
    fs,
    io::{self, Read},
    path::Path,
};

/// 解完后写在目录旁边的标记，内容是版本。
const STAMP: &str = "assets.version";
/// 解到一半的目录。
const PARTIAL: &str = "assets.partial";

/// 保证 `root/assets` 是 `version` 这一版的资源，已经是就直接返回 `false`。
///
/// 先解到旁边再改名，中途被系统结束时下次重来，不会留下缺文件的资源。
pub fn unpack(archive: impl Read, version: &str, root: &Path) -> io::Result<bool> {
    let (stamp, ready, partial) = (root.join(STAMP), root.join("assets"), root.join(PARTIAL));
    if ready.is_dir() && fs::read_to_string(&stamp).is_ok_and(|v| v == version) {
        return Ok(false);
    }
    // 标记先删：后面任何一步断掉都要重来。
    for gone in [fs::remove_file(&stamp), remove_dir(&partial)] {
        gone.or_else(|e| match e.kind() {
            io::ErrorKind::NotFound => Ok(()),
            _ => Err(e),
        })?;
    }
    fs::create_dir_all(&partial)?;
    tar::Archive::new(archive).unpack(&partial)?;
    if ready.exists() {
        remove_dir(&ready)?;
    }
    fs::rename(partial.join("assets"), &ready)?;
    remove_dir(&partial)?;
    fs::write(&stamp, version)?;
    Ok(true)
}

fn remove_dir(dir: &Path) -> io::Result<()> {
    fs::remove_dir_all(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let mut out = tar::Builder::new(Vec::new());
        for (name, text) in files {
            let mut head = tar::Header::new_gnu();
            head.set_size(text.len() as u64);
            head.set_mode(0o644);
            out.append_data(&mut head, name, text.as_bytes()).unwrap();
        }
        out.into_inner().unwrap()
    }

    #[test]
    fn unpacks_once_per_version_and_drops_old_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let one = archive(&[("assets/a/x.txt", "1"), ("assets/old.txt", "1")]);
        assert!(unpack(&one[..], "v1", root).unwrap());
        assert!(!unpack(&one[..], "v1", root).unwrap());
        let two = archive(&[("assets/a/x.txt", "2")]);
        assert!(unpack(&two[..], "v2", root).unwrap());
        let text = fs::read_to_string(root.join("assets/a/x.txt")).unwrap();
        assert_eq!(text, "2");
        assert!(!root.join("assets/old.txt").exists());
    }

    #[test]
    fn a_broken_archive_is_retried() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let good = archive(&[("assets/x.txt", "full text")]);
        assert!(unpack(&good[..514], "v1", root).is_err());
        assert!(unpack(&good[..], "v1", root).unwrap());
        assert!(root.join("assets/x.txt").is_file());
    }
}
