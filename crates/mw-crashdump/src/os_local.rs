//! Windows 与 macOS：直接转储当前进程。

use std::fs::File;
use std::io;
use std::path::Path;

fn other(err: impl std::fmt::Display) -> io::Error {
    io::Error::other(err.to_string())
}

/// Windows：由系统接口转储当前进程与当前线程。
#[cfg(target_os = "windows")]
pub(crate) fn dump_self(path: &Path) -> io::Result<()> {
    use minidump_writer::minidump_writer::MinidumpWriter;
    let mut file = File::create(path)?;
    MinidumpWriter::dump_local_context(None, None, None, &mut file).map_err(other)
}

/// macOS：转储当前任务。
#[cfg(target_os = "macos")]
pub(crate) fn dump_self(path: &Path) -> io::Result<()> {
    use minidump_writer::minidump_writer::MinidumpWriter;
    let mut file = File::create(path)?;
    let mut writer = MinidumpWriter::new(None, None);
    writer.dump(&mut file).map(|_| ()).map_err(other)
}
